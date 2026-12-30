//! Sessione di lavoro di OxiPad, formato nuovo e versionato (D-01/ADR-0008).
//!
//! Il `session.json` della 2.3.0 resta leggibile da [`crate::Session`] per la
//! migrazione una tantum. Questo modulo è la fonte di verità per OxiPad:
//! schema esplicito, tab con cursore, pannelli e dimensioni del layout.
//!
//! Il salvataggio è atomico e conserva una copia `.bak` della sessione
//! precedente: un crash non lascia mai un file troncato.

use std::fs::{self};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::SessionError;

/// Versione del formato sessione scritta nel campo `schema`.
pub const WORKSPACE_SCHEMA: u32 = 1;

fn schema_one() -> u32 {
    WORKSPACE_SCHEMA
}

/// Un file aperto con la posizione del cursore.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTab {
    pub path: PathBuf,
    #[serde(default)]
    pub line: u32,
    #[serde(default)]
    pub col: u32,
    /// Aperto come foglio di calcolo (CSV/TSV; XLSX e ODS lo sono sempre).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sheet: bool,
}

impl WorkspaceTab {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            line: 0,
            col: 0,
            sheet: false,
        }
    }
}

/// Pannello anteprima (oltre i 12 dock laterali).
pub const PANEL_PREVIEW: u8 = 12;
/// Pannello «Cerca e sostituisci».
pub const PANEL_FIND: u8 = 21;
/// Pannello caratteri.
pub const PANEL_CHARACTER: u8 = 22;
/// Pannello diagnostica RefCheck.
pub const PANEL_REFCHECK: u8 = 23;
/// Pannelli inferiori: Build, Appunti, Dati, REST, Ricerca avanzata,
/// LanguageTool, Riferimenti LaTeX, Frequenza parole, Cerca e sostituisci,
/// Caratteri, diagnostica RefCheck.
pub const BOTTOM_PANELS: [u8; 11] = [13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23];
/// Totale pannelli agganciabili (12 laterali + anteprima + 11 inferiori).
pub const PANELS_TOTAL: u8 = 24;

/// Indice salvato di `bottom_tab` per un pannello inferiore, se lo è.
#[must_use]
pub fn bottom_tab_of(panel: u8) -> Option<usize> {
    match panel {
        13 => Some(0),
        14 => Some(3),
        15 => Some(4),
        16 => Some(5),
        17 => Some(6),
        18 => Some(7),
        19 => Some(8),
        20 => Some(9),
        21 => Some(10),
        22 => Some(11),
        23 => Some(12),
        _ => None,
    }
}

/// Pannello inferiore per indice salvato. `1` (terminale unificato) e
/// `2` (legacy) ricadono su Build.
#[must_use]
pub fn panel_of_bottom_tab(tab: usize) -> Option<u8> {
    match tab {
        0..=2 => Some(13),
        3 => Some(14),
        4 => Some(15),
        5 => Some(16),
        6 => Some(17),
        7 => Some(18),
        8 => Some(19),
        9 => Some(20),
        10 => Some(21),
        11 => Some(22),
        12 => Some(23),
        _ => None,
    }
}

/// Area di aggancio di un pannello (stile QDockWidget).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DockArea {
    Left,
    Right,
    Top,
    Bottom,
}

impl DockArea {
    pub const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Top, Self::Bottom];

    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Right => 1,
            Self::Top => 2,
            Self::Bottom => 3,
        }
    }

    #[must_use]
    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    /// L'area si sviluppa in verticale (colonna): Left/Right.
    #[must_use]
    pub fn vertical(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }

    /// Dimensione di default (px logici) quando non salvata.
    #[must_use]
    pub fn default_size(self) -> u16 {
        match self {
            Self::Left | Self::Right => 240,
            Self::Top | Self::Bottom => 180,
        }
    }
}

/// Gruppo a schede: pannelli impilati, uno visibile (quello attivo).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DockGroup {
    #[serde(default)]
    pub id: u32,
    #[serde(default)]
    pub panels: Vec<u8>,
    /// Indice in `panels` del pannello attivo.
    #[serde(default)]
    pub active: usize,
    /// Peso verticale/orizzontale nel gruppo dell'area (0 = quota uguale).
    #[serde(default)]
    pub weight: u16,
}

/// Stato di un'area: gruppi in sequenza e dimensione (px logici).
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DockAreaState {
    #[serde(default)]
    pub groups: Vec<DockGroup>,
    /// 0 = non salvata, vale `DockArea::default_size`.
    #[serde(default)]
    pub size: u16,
}

impl DockAreaState {
    #[must_use]
    pub fn size_or(&self, area: DockArea) -> u16 {
        if self.size == 0 {
            area.default_size()
        } else {
            self.size
        }
    }
}

/// Layout di aggancio completo: aree, bit di visibilità, contatore gruppi.
///
/// Un pannello è sempre membro di esattamente un gruppo; chiuderlo
/// toglie solo il bit in `open`. I campi legacy di [`Panels`] restano
/// mirror derivati ([`Panels::sync_legacy`]) finché il desktop non
/// adotta il modello come unica fonte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DockLayout {
    #[serde(default)]
    pub areas: [DockAreaState; 4],
    /// Bit `i` = pannello `i` visibile.
    #[serde(default)]
    pub open: u32,
    /// Prossimo id di gruppo libero.
    #[serde(default)]
    pub next_group: u32,
}

impl Default for DockLayout {
    fn default() -> Self {
        Self {
            areas: [
                DockAreaState::default(),
                DockAreaState::default(),
                DockAreaState::default(),
                DockAreaState::default(),
            ],
            open: 0,
            next_group: 1,
        }
    }
}

/// Pannelli e loro dimensioni, in pixel logici.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Panels {
    /// Dock aperti, un bit ciascuno: 0 file, 1 struttura, 2 plugin,
    /// 3 cerca nei file, 4 progetto, 5 include, 6 git, 7 JSON/XML, 8 hex, 9 ricerca web.
    /// All'avvio nessuno, come nell'upstream. `u16` dal 2026-12-13 (prima
    /// `u8`): le sessioni salvate restano leggibili.
    #[serde(default)]
    pub docks_open: u16,
    /// Dock agganciati a destra (gli altri stanno a sinistra).
    #[serde(default = "docks_right")]
    pub docks_right: u16,
    /// Larghezza della colonna dei dock di destra.
    #[serde(default = "left_width")]
    pub docks_right_width: u16,
    /// Altezza del pannello Cerca/Sostituisci.
    #[serde(default = "find_height")]
    pub find_height: u16,
    #[serde(default)]
    pub bottom_open: bool,
    /// 0 = build, 1 = terminale, 2 = preview.
    #[serde(default)]
    pub bottom_tab: usize,
    #[serde(default = "left_width")]
    pub left_width: u16,
    #[serde(default = "bottom_height")]
    pub bottom_height: u16,
    /// Pannello dell'anteprima PDF/Markdown, a destra dell'editor.
    #[serde(default)]
    pub right_open: bool,
    #[serde(default = "right_width")]
    pub right_width: u16,
    /// Vista divisa in due editor, orientamento e percentuale del primo.
    #[serde(default)]
    pub split_open: bool,
    #[serde(default)]
    pub split_top_bottom: bool,
    #[serde(default = "split_ratio")]
    pub split_ratio: u16,
    /// Layout ad aree/gruppi. Vuoto nelle sessioni vecchie: la
    /// migrazione dai campi legacy avviene in caricamento.
    #[serde(default)]
    pub dock_layout: DockLayout,
}

/// Struttura e include a destra, come nell'upstream.
fn docks_right() -> u16 {
    1 << 1 | 1 << 5 | 1 << 7 | 1 << 10
}
fn find_height() -> u16 {
    360
}
fn left_width() -> u16 {
    240
}
fn bottom_height() -> u16 {
    180
}
fn right_width() -> u16 {
    480
}
/// Percentuale del primo pannello nella vista divisa (50% = metà esatta).
fn split_ratio() -> u16 {
    50
}

/// Numero dei dock.
pub const DOCKS: usize = 12;

impl Panels {
    #[must_use]
    pub fn dock_open(&self, dock: usize) -> bool {
        dock < DOCKS && self.docks_open & (1 << dock) != 0
    }

    pub fn set_dock(&mut self, dock: usize, open: bool) {
        if dock < DOCKS {
            self.docks_open = (self.docks_open & !(1 << dock)) | (u16::from(open) << dock);
            self.set_panel_bit(dock as u8, open);
        }
    }

    #[must_use]
    pub fn dock_on_right(&self, dock: usize) -> bool {
        dock < DOCKS && self.docks_right & (1 << dock) != 0
    }

    pub fn set_dock_side(&mut self, dock: usize, right: bool) {
        if dock < DOCKS {
            self.docks_right = (self.docks_right & !(1 << dock)) | (u16::from(right) << dock);
            if self.has_dock_layout() {
                let area = if right {
                    DockArea::Right
                } else {
                    DockArea::Left
                };
                self.relocate(dock as u8, area);
            }
        }
    }

    // ----- layout ad aree/gruppi -------------------------------------------

    /// Vero se il layout ad aree è popolato (sessioni migrata o nuove).
    #[must_use]
    pub fn has_dock_layout(&self) -> bool {
        self.dock_layout
            .areas
            .iter()
            .any(|area| !area.groups.is_empty())
    }

    #[must_use]
    pub fn panel_open(&self, panel: u8) -> bool {
        panel < PANELS_TOTAL && self.dock_layout.open & (1u32 << panel) != 0
    }

    fn set_panel_bit(&mut self, panel: u8, open: bool) {
        if panel < PANELS_TOTAL {
            self.dock_layout.open =
                (self.dock_layout.open & !(1u32 << panel)) | (u32::from(open) << panel);
        }
    }

    /// Imposta la visibilità di un pannello qualunque (0..=23).
    pub fn set_panel(&mut self, panel: u8, open: bool) {
        if panel >= PANELS_TOTAL {
            return;
        }
        self.set_panel_bit(panel, open);
        if let Some((area, group, _)) = self.panel_location(panel) {
            let area_state = &mut self.dock_layout.areas[area.index()];
            fix_group_active(&mut area_state.groups[group], self.dock_layout.open);
        }
        self.sync_legacy();
    }

    /// `(area, indice gruppo, indice scheda)` di un pannello, se presente.
    #[must_use]
    pub fn panel_location(&self, panel: u8) -> Option<(DockArea, usize, usize)> {
        for area in DockArea::ALL {
            for (group_index, group) in self.dock_layout.areas[area.index()]
                .groups
                .iter()
                .enumerate()
            {
                if let Some(tab_index) = group.panels.iter().position(|entry| *entry == panel) {
                    return Some((area, group_index, tab_index));
                }
            }
        }
        None
    }

    /// Rende un pannello attivo nel suo gruppo e visibile.
    pub fn activate_panel(&mut self, panel: u8) {
        if panel >= PANELS_TOTAL {
            return;
        }
        self.set_panel_bit(panel, true);
        if let Some((area, group, tab)) = self.panel_location(panel) {
            self.dock_layout.areas[area.index()].groups[group].active = tab;
        }
        self.sync_legacy();
    }

    /// Crea un nuovo gruppo nell'area con `first` come unico pannello.
    pub fn new_group(&mut self, area: DockArea, first: u8) -> u32 {
        self.extract_panel(first);
        let id = self.dock_layout.next_group;
        self.dock_layout.next_group += 1;
        self.dock_layout.areas[area.index()].groups.push(DockGroup {
            id,
            panels: vec![first],
            active: 0,
            weight: 0,
        });
        self.sync_legacy();
        id
    }

    /// Sposta un pannello in un'area/gruppo. `group = None` crea un nuovo
    /// gruppo in coda all'area; `Some(id)` inserisce nella scheda `index`
    /// di quel gruppo. Il pannello spostato diventa attivo nel gruppo.
    pub fn move_panel(&mut self, panel: u8, area: DockArea, group: Option<u32>, index: usize) {
        if panel >= PANELS_TOTAL {
            return;
        }
        self.extract_panel(panel);
        let area_state = &mut self.dock_layout.areas[area.index()];
        let group_index =
            match group.and_then(|id| area_state.groups.iter().position(|entry| entry.id == id)) {
                Some(at) => at,
                None => {
                    let id = self.dock_layout.next_group;
                    self.dock_layout.next_group += 1;
                    area_state.groups.push(DockGroup {
                        id,
                        panels: Vec::new(),
                        active: 0,
                        weight: 0,
                    });
                    area_state.groups.len() - 1
                }
            };
        let target = &mut area_state.groups[group_index];
        let at = index.min(target.panels.len());
        target.panels.insert(at, panel);
        target.active = at;
        self.sync_legacy();
    }

    fn extract_panel(&mut self, panel: u8) {
        let Some((area, group, _)) = self.panel_location(panel) else {
            return;
        };
        let area_state = &mut self.dock_layout.areas[area.index()];
        let entry = &mut area_state.groups[group];
        entry.panels.retain(|candidate| *candidate != panel);
        if entry.panels.is_empty() {
            area_state.groups.remove(group);
        } else {
            fix_group_active(entry, self.dock_layout.open);
        }
    }

    /// Sposta in coda al primo gruppo dell'area (o in un gruppo nuovo).
    fn relocate(&mut self, panel: u8, area: DockArea) {
        if panel >= PANELS_TOTAL {
            return;
        }
        self.extract_panel(panel);
        let area_state = &mut self.dock_layout.areas[area.index()];
        if area_state.groups.is_empty() {
            let id = self.dock_layout.next_group;
            self.dock_layout.next_group += 1;
            area_state.groups.push(DockGroup {
                id,
                panels: Vec::new(),
                active: 0,
                weight: 0,
            });
        }
        area_state.groups[0].panels.push(panel);
    }

    /// Ripara invarianti strutturali senza toccare i campi legacy:
    /// ogni pannello esattamente una volta, gruppi non vuoti, `active`
    /// entro i limiti e su un pannello aperto se ce n'è uno.
    pub fn normalize(&mut self) {
        if !self.has_dock_layout() {
            return;
        }
        let mut seen = [false; PANELS_TOTAL as usize];
        for area in DockArea::ALL {
            let state = &mut self.dock_layout.areas[area.index()];
            state.groups.retain_mut(|group| {
                group.panels.retain(|panel| {
                    panel < &PANELS_TOTAL && !seen[*panel as usize] && {
                        seen[*panel as usize] = true;
                        true
                    }
                });
                !group.panels.is_empty()
            });
        }
        // Pannelli mancanti: ammessi nella loro casa di default.
        for panel in 0..PANELS_TOTAL {
            if seen[panel as usize] {
                continue;
            }
            let area = default_home(panel);
            let state = &mut self.dock_layout.areas[area.index()];
            if state.groups.is_empty() {
                let id = self.dock_layout.next_group;
                self.dock_layout.next_group = self.dock_layout.next_group.saturating_add(1);
                state.groups.push(DockGroup {
                    id,
                    panels: Vec::new(),
                    active: 0,
                    weight: 0,
                });
            }
            state.groups[0].panels.push(panel);
        }
        for area in DockArea::ALL {
            for group in &mut self.dock_layout.areas[area.index()].groups {
                fix_group_active(group, self.dock_layout.open);
            }
        }
        let max_id = self
            .dock_layout
            .areas
            .iter()
            .flat_map(|area| area.groups.iter().map(|group| group.id))
            .max()
            .unwrap_or(0);
        self.dock_layout.next_group = self.dock_layout.next_group.max(max_id.saturating_add(1));
    }

    /// Riallinea i campi legacy dal layout (mirror per il codice esistente).
    pub fn sync_legacy(&mut self) {
        if !self.has_dock_layout() {
            return;
        }
        let open = self.dock_layout.open;
        self.docks_open = (open & 0x0fff) as u16;
        let mut right = 0u16;
        for (group_index, group) in self.dock_layout.areas[DockArea::Right.index()]
            .groups
            .iter()
            .enumerate()
        {
            let _ = group_index;
            for panel in &group.panels {
                if *panel < DOCKS as u8 {
                    right |= 1 << panel;
                }
            }
        }
        self.docks_right = right;
        self.right_open = self.panel_open(PANEL_PREVIEW);
        // `bottom_open` descrive la STRISCIA inferiore: conta solo i
        // pannelli inferiori aperti nell'area Bottom. Un pannello
        // inferiore spostato altrove (es. Clip a destra) non la tiene
        // aperta — e chiudere l'ultimo pannello in basso non deve
        // lasciare un mirror che al prossimo reconcile lo riapre.
        self.bottom_open = BOTTOM_PANELS.iter().any(|panel| {
            self.panel_open(*panel)
                && self
                    .panel_location(*panel)
                    .is_some_and(|(area, _, _)| area == DockArea::Bottom)
        });
        if let Some(tab) = self.dock_layout.areas[DockArea::Bottom.index()]
            .groups
            .iter()
            .find_map(|group| {
                group
                    .panels
                    .get(group.active)
                    .filter(|panel| self.panel_open(**panel))
                    .and_then(|panel| bottom_tab_of(*panel))
            })
        {
            self.bottom_tab = tab;
        }
        self.left_width = self.dock_layout.areas[DockArea::Left.index()].size_or(DockArea::Left);
        self.docks_right_width =
            self.dock_layout.areas[DockArea::Right.index()].size_or(DockArea::Right);
        self.bottom_height =
            self.dock_layout.areas[DockArea::Bottom.index()].size_or(DockArea::Bottom);
    }

    /// Costruisce il layout dai campi legacy (sessioni vecchie o default).
    /// `dock_order` è la sequenza verticale desiderata dei 12 dock;
    /// `preview_area` dove vive l'anteprima (da impostazione desktop).
    pub fn migrate_legacy(&mut self, dock_order: &[usize], preview_area: DockArea) {
        let mut layout = DockLayout::default();
        let mut next_id = 1u32;
        let mut make_group = |panels: Vec<u8>, active: usize| {
            let group = DockGroup {
                id: next_id,
                panels,
                active,
                weight: 0,
            };
            next_id += 1;
            group
        };
        // Laterali: gruppo sinistro e destro, attivi sul primo aperto.
        for right in [false, true] {
            let panels: Vec<u8> = dock_order
                .iter()
                .filter(|dock| **dock < DOCKS && self.dock_on_right(**dock) == right)
                .map(|dock| *dock as u8)
                .collect();
            if panels.is_empty() {
                continue;
            }
            let active = panels
                .iter()
                .position(|panel| self.dock_open(usize::from(*panel)))
                .unwrap_or(0);
            let area = if right {
                DockArea::Right
            } else {
                DockArea::Left
            };
            layout.areas[area.index()]
                .groups
                .push(make_group(panels, active));
        }
        // Inferiori: un gruppo, attivo sulla scheda salvata.
        let bottom_active_panel = panel_of_bottom_tab(self.bottom_tab).unwrap_or(13);
        let bottom_active = BOTTOM_PANELS
            .iter()
            .position(|panel| *panel == bottom_active_panel)
            .unwrap_or(0);
        layout.areas[DockArea::Bottom.index()]
            .groups
            .push(make_group(BOTTOM_PANELS.to_vec(), bottom_active));
        // Anteprima: gruppo proprio nell'area scelta.
        let preview_group = make_group(vec![PANEL_PREVIEW], 0);
        layout.areas[preview_area.index()]
            .groups
            .push(preview_group);
        // Dimensioni dalle colonne legacy.
        layout.areas[DockArea::Left.index()].size = self.left_width;
        layout.areas[DockArea::Right.index()].size = self.docks_right_width;
        layout.areas[DockArea::Bottom.index()].size = self.bottom_height;
        layout.next_group = next_id;
        // Bit di visibilità dai campi legacy.
        let mut open = self.docks_open as u32;
        if self.right_open {
            open |= 1u32 << PANEL_PREVIEW;
        }
        if self.bottom_open {
            for panel in [13u8, 14, 15, bottom_active_panel] {
                open |= 1u32 << panel;
            }
        }
        layout.open = open;
        self.dock_layout = layout;
        self.sync_legacy();
    }
}

/// Casa di default di un pannello mancante in `normalize`.
fn default_home(panel: u8) -> DockArea {
    match panel {
        0..=11 => DockArea::Left,
        PANEL_PREVIEW => DockArea::Right,
        _ => DockArea::Bottom,
    }
}

/// `active` sul primo pannello aperto del gruppo, se esisteve altrimenti
/// clampato entro i limiti.
fn fix_group_active(group: &mut DockGroup, open_bits: u32) {
    if group.panels.is_empty() {
        group.active = 0;
        return;
    }
    group.active = group.active.min(group.panels.len() - 1);
    let active_open = group
        .panels
        .get(group.active)
        .is_some_and(|panel| open_bits & (1u32 << panel) != 0);
    if !active_open
        && let Some(at) = group
            .panels
            .iter()
            .position(|panel| open_bits & (1u32 << panel) != 0)
    {
        group.active = at;
    }
}

impl Default for Panels {
    fn default() -> Self {
        let mut panels = Self {
            docks_open: 0,
            find_height: find_height(),
            docks_right: docks_right(),
            docks_right_width: left_width(),
            bottom_open: false,
            bottom_tab: 0,
            left_width: left_width(),
            bottom_height: bottom_height(),
            right_open: false,
            right_width: right_width(),
            split_open: false,
            split_top_bottom: false,
            split_ratio: split_ratio(),
            dock_layout: DockLayout::default(),
        };
        // Layout vuoto migrato dai campi legacy di default (ordine naturale,
        // anteprima a destra): ogni pannello è membro di esattamente un gruppo.
        panels.migrate_legacy(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11], DockArea::Right);
        panels
    }
}

/// Contenuto non salvato su disco, conservato nella sessione.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnsavedContent {
    pub content: String,
    #[serde(default)]
    pub path: Option<PathBuf>,
    /// File XLS/XLSX/ODS da cui è stato importato il foglio, se presente.
    #[serde(default)]
    pub spreadsheet_source: Option<PathBuf>,
    /// File ODT da cui è stato estratto il testo Markdown, se presente.
    #[serde(default)]
    pub odt_source: Option<PathBuf>,
    /// Buffer di una scheda foglio di calcolo (testo CSV/TSV).
    #[serde(default)]
    pub sheet: bool,
    #[serde(default)]
    pub line: u32,
    #[serde(default)]
    pub col: u32,
    /// Documento enorme: `content` è vuoto e valgono le sole modifiche
    /// rispetto al file su disco.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edits: Option<FileEdits>,
}

/// Modifiche non salvate rispetto a un file su disco, valide solo finché
/// il file ha ancora questa dimensione e questa data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEdits {
    pub size: u64,
    /// Data di modifica in nanosecondi dall'epoca Unix.
    pub modified_ns: u64,
    /// `(inizio, fine, testo)` in byte del testo su disco, senza BOM.
    pub edits: Vec<(u64, u64, String)>,
}

/// Sessione completa di OxiPad.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workspace {
    #[serde(default = "schema_one")]
    pub schema: u32,
    /// Indice del tab attivo in `tabs` (0 se vuoto).
    #[serde(default)]
    pub active: usize,
    #[serde(default)]
    pub tabs: Vec<WorkspaceTab>,
    #[serde(default)]
    pub panels: Panels,
    /// Buffer modificati o senza nome, con il contenuto completo.
    #[serde(default)]
    pub unsaved: Vec<UnsavedContent>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            schema: WORKSPACE_SCHEMA,
            active: 0,
            tabs: Vec::new(),
            panels: Panels::default(),
            unsaved: Vec::new(),
        }
    }
}

/// Best effort: rende durevole il rename della sessione al livello della
/// directory (su filesystem che non supportano `fsync` sulla directory non
/// deve far fallire un salvataggio già avvenuto).
fn sync_parent_dir(path: &Path) {
    #[cfg(unix)]
    if let Some(parent) = path.parent()
        && let Ok(dir) = fs::File::open(if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        })
    {
        let _ = dir.sync_all();
    }
    #[cfg(not(unix))]
    let _ = path;
}

impl Workspace {
    pub fn new() -> Self {
        Self::default()
    }

    /// Legge e valida una sessione; un file assente dà la sessione vuota.
    pub fn load_or_default(path: impl AsRef<Path>) -> Result<Self, SessionError> {
        match fs::read(path) {
            Ok(bytes) => Self::from_json(&bytes),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::new()),
            Err(error) => Err(error.into()),
        }
    }

    pub fn from_json(bytes: &[u8]) -> Result<Self, SessionError> {
        let mut workspace: Self = serde_json::from_slice(bytes)?;
        workspace.validate()?;
        // Riparazione strutturale del layout ad aree, se presente. Niente
        // `sync_legacy` al caricamento: i campi legacy devono tornare
        // byte-identici a quelli parsati. Layout vuoto = sessione vecchia,
        // il desktop lo migra con l'ordine delle impostazioni all'avvio.
        if workspace.panels.has_dock_layout() {
            workspace.panels.normalize();
        }
        Ok(workspace)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("Workspace è serializzabile")
    }

    /// Salva in modo atomico, con backup `.bak` della versione precedente.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), SessionError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        if path.is_file() {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| "session".to_string());
            let backup = path.with_file_name(format!("{name}.bak"));
            fs::copy(path, &backup)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&backup, fs::Permissions::from_mode(0o600));
            }
        }
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let serial = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let temporary = path.with_file_name(format!(
            ".{}.tmp-{}-{serial}",
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| "session".to_string()),
            std::process::id()
        ));
        let result = (|| -> Result<(), io::Error> {
            // La sessione contiene anche i buffer non salvati: nasce 0600.
            let mut options = fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut file = options.open(&temporary)?;
            file.write_all(self.to_json().as_bytes())?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, path)?;
            sync_parent_dir(path);
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result.map_err(SessionError::Io)
    }

    fn validate(&self) -> Result<(), SessionError> {
        if self.schema != WORKSPACE_SCHEMA {
            return Err(SessionError::Invalid("unsupported workspace schema"));
        }
        if !self.tabs.is_empty() && self.active >= self.tabs.len() {
            return Err(SessionError::Invalid("active tab out of range"));
        }
        if usize::from(self.panels.docks_open) >= 1 << DOCKS || self.panels.bottom_tab > 12 {
            return Err(SessionError::Invalid("panel tab out of range"));
        }
        for tab in &self.tabs {
            if tab.path.as_os_str().is_empty() {
                return Err(SessionError::Invalid("tab without path"));
            }
        }
        for buffer in &self.unsaved {
            if buffer
                .path
                .as_ref()
                .is_some_and(|path| path.as_os_str().is_empty())
            {
                return Err(SessionError::Invalid("unsaved buffer with empty path"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("oxi-session-{name}-{}-{stamp}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn round_trip_preserves_tabs_and_panels() {
        let mut workspace = Workspace::new();
        workspace.tabs.push(WorkspaceTab {
            path: PathBuf::from("/tmp/a.tex"),
            line: 12,
            col: 4,
            sheet: true,
        });
        workspace.active = 0;
        workspace.panels.bottom_open = true;
        workspace.panels.bottom_tab = 2;
        let json = workspace.to_json();
        assert_eq!(Workspace::from_json(json.as_bytes()).unwrap(), workspace);
    }

    #[test]
    fn unsaved_buffers_round_trip() {
        let mut workspace = Workspace::new();
        workspace.unsaved.push(UnsavedContent {
            content: "non salvato\n".to_string(),
            path: None,
            spreadsheet_source: None,
            odt_source: None,
            sheet: false,
            line: 1,
            col: 0,
            edits: None,
        });
        let json = workspace.to_json();
        assert_eq!(Workspace::from_json(json.as_bytes()).unwrap(), workspace);
    }

    #[test]
    fn missing_file_is_an_empty_workspace() {
        let dir = temp_dir("missing");
        let workspace = Workspace::load_or_default(dir.join("nope.json")).unwrap();
        assert!(workspace.tabs.is_empty());
        assert_eq!(workspace.schema, WORKSPACE_SCHEMA);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn future_schema_is_rejected() {
        let bad = br#"{"schema": 2, "tabs": []}"#;
        assert!(Workspace::from_json(bad).is_err());
    }

    #[test]
    fn active_index_must_exist() {
        let bad = br#"{"schema":1,"active":3,"tabs":[{"path":"/tmp/a"}]}"#;
        assert!(Workspace::from_json(bad).is_err());
    }

    #[test]
    fn docks_start_closed_and_remember_side() {
        let old = br#"{"schema":1,"tabs":[],"panels":{"left_open":true,"left_tab":4}}"#;
        let mut panels = Workspace::from_json(old).unwrap().panels;
        assert_eq!(panels.docks_open, 0);
        assert!(panels.dock_on_right(1) && !panels.dock_on_right(0));
        panels.set_dock(4, true);
        panels.set_dock_side(4, true);
        assert!(panels.dock_open(4) && panels.dock_on_right(4));
        panels.set_dock(4, false);
        assert!(!panels.dock_open(4));
        let bad = br#"{"schema":1,"tabs":[],"panels":{"docks_open":5000}}"#;
        assert!(Workspace::from_json(bad).is_err());
    }

    #[test]
    fn save_creates_backup_and_is_atomic() {
        let dir = temp_dir("save");
        let path = dir.join("session.json");
        let mut first = Workspace::new();
        first.tabs.push(WorkspaceTab::new("/tmp/a.tex"));
        first.save(&path).unwrap();
        let mut second = first.clone();
        second.active = 0;
        second.panels.bottom_open = true;
        second.save(&path).unwrap();

        assert!(path.with_file_name("session.json.bak").is_file());
        assert_eq!(Workspace::load_or_default(&path).unwrap(), second);
        assert!(fs::read_dir(&dir).unwrap().all(|entry| {
            !entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains(".tmp-")
        }));
        fs::remove_dir_all(dir).unwrap();
    }

    fn assert_every_panel_once(panels: &Panels) {
        let mut counts = vec![0usize; PANELS_TOTAL as usize];
        for area in DockArea::ALL {
            for group in &panels.dock_layout.areas[area.index()].groups {
                assert!(!group.panels.is_empty(), "empty group in {area:?}");
                assert!(group.active < group.panels.len(), "active out of range");
                for panel in &group.panels {
                    assert!(*panel < PANELS_TOTAL, "panel {panel} out of range");
                    counts[*panel as usize] += 1;
                }
            }
        }
        assert_eq!(counts, vec![1usize; PANELS_TOTAL as usize]);
        for panel in 0..PANELS_TOTAL {
            assert!(
                panels.panel_location(panel).is_some(),
                "panel {panel} missing"
            );
        }
    }

    #[test]
    fn default_layout_has_every_panel_once() {
        let panels = Panels::default();
        assert!(panels.has_dock_layout());
        assert_every_panel_once(&panels);
        assert_eq!(panels.dock_layout.open, 0);
        // Ordine naturale, anteprima a destra: default upstream
        // (struttura/include/… a destra: bit 1, 5, 7, 10).
        let left = &panels.dock_layout.areas[DockArea::Left.index()];
        assert_eq!(left.groups[0].panels, vec![0, 2, 3, 4, 6, 8, 9, 11]);
        let right = &panels.dock_layout.areas[DockArea::Right.index()];
        assert_eq!(right.groups[0].panels, vec![1, 5, 7, 10]);
        assert_eq!(right.groups[1].panels, vec![PANEL_PREVIEW]);
        assert_eq!(
            panels.dock_layout.areas[DockArea::Bottom.index()].groups[0].panels,
            BOTTOM_PANELS.to_vec()
        );
        assert!(
            panels.dock_layout.areas[DockArea::Top.index()]
                .groups
                .is_empty()
        );
        assert_eq!(panels.panel_location(0), Some((DockArea::Left, 0, 0)));
        assert_eq!(panels.panel_location(1), Some((DockArea::Right, 0, 0)));
        assert_eq!(
            panels.panel_location(PANEL_PREVIEW),
            Some((DockArea::Right, 1, 0))
        );
        assert_eq!(panels.panel_location(13), Some((DockArea::Bottom, 0, 0)));
    }

    #[test]
    fn bottom_tabs_map_new_panels_19_and_20() {
        assert_eq!(PANELS_TOTAL, 24);
        assert_eq!(BOTTOM_PANELS, [13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23]);
        assert_eq!(bottom_tab_of(19), Some(8));
        assert_eq!(bottom_tab_of(20), Some(9));
        assert_eq!(bottom_tab_of(PANEL_FIND), Some(10));
        assert_eq!(bottom_tab_of(PANEL_CHARACTER), Some(11));
        assert_eq!(bottom_tab_of(PANEL_REFCHECK), Some(12));
        assert_eq!(panel_of_bottom_tab(8), Some(19));
        assert_eq!(panel_of_bottom_tab(9), Some(20));
        assert_eq!(panel_of_bottom_tab(10), Some(PANEL_FIND));
        assert_eq!(panel_of_bottom_tab(11), Some(PANEL_CHARACTER));
        assert_eq!(panel_of_bottom_tab(12), Some(PANEL_REFCHECK));
        assert_eq!(panel_of_bottom_tab(13), None);
        let panels = Panels::default();
        assert_eq!(panels.panel_location(19), Some((DockArea::Bottom, 0, 6)));
        assert_eq!(panels.panel_location(20), Some((DockArea::Bottom, 0, 7)));
        assert_eq!(
            panels.panel_location(PANEL_FIND),
            Some((DockArea::Bottom, 0, 8))
        );
        assert_eq!(
            panels.panel_location(PANEL_CHARACTER),
            Some((DockArea::Bottom, 0, 9))
        );
        assert_eq!(
            panels.panel_location(PANEL_REFCHECK),
            Some((DockArea::Bottom, 0, 10))
        );
        // Sessioni salvate con le nuove schede restano valide.
        let json = br#"{"schema":1,"tabs":[],"panels":{"bottom_tab":9}}"#;
        assert_eq!(Workspace::from_json(json).unwrap().panels.bottom_tab, 9);
        let json = br#"{"schema":1,"tabs":[],"panels":{"bottom_tab":12}}"#;
        assert_eq!(Workspace::from_json(json).unwrap().panels.bottom_tab, 12);
    }

    #[test]
    fn sync_legacy_bottom_open_counts_only_panels_in_bottom_area() {
        let json = br#"{"schema":1,"tabs":[],"panels":{
            "docks_open":35,"docks_right":34,"docks_right_width":260,
            "bottom_open":true,"bottom_tab":3,"left_width":300,
            "bottom_height":200,"right_open":true,"right_width":480}}"#;
        let mut panels = Workspace::from_json(json).unwrap().panels;
        let order = [2usize, 0, 1, 3, 4, 5, 6, 7, 8, 9, 10, 11];
        panels.migrate_legacy(&order, DockArea::Right);
        // Panel 14 (Clip, bottom_tab 3) aperto in basso dopo la migrazione
        // (la migrazione accende anche 13 e 15: li chiudiamo per isolare 14).
        assert!(panels.panel_open(14));
        assert!(panels.bottom_open);
        assert_eq!(panels.bottom_tab, 3);
        panels.set_panel(13, false);
        panels.set_panel(15, false);
        assert!(panels.bottom_open, "resta aperto solo 14, in basso");
        // Spostato a destra: aperto, ma la striscia inferiore non è più
        // "aperta" per il mirror (e bottom_tab non lo riattiva da lì).
        panels.move_panel(14, DockArea::Right, None, usize::MAX);
        assert!(panels.panel_open(14));
        assert!(!panels.bottom_open);
        // Di nuovo in basso: mirror coerente.
        panels.move_panel(14, DockArea::Bottom, None, usize::MAX);
        assert!(panels.bottom_open);
        assert_eq!(panels.bottom_tab, 3);
        // Chiuso: bottom_open cade (niente mirror stantio da riaprire).
        panels.set_panel(14, false);
        assert!(!panels.bottom_open);
    }

    #[test]
    fn schema1_migrates_losslessly() {
        // v1 scritta a mano, senza `dock_layout`: bit 0,1,5 aperti;
        // bit 1,5 a destra; bottom_tab 3 (= pannello 14); anteprima aperta.
        let json = br#"{"schema":1,"tabs":[],"panels":{
            "docks_open":35,"docks_right":34,"docks_right_width":260,
            "bottom_open":true,"bottom_tab":3,"left_width":300,
            "bottom_height":200,"right_open":true,"right_width":480}}"#;
        let mut panels = Workspace::from_json(json).unwrap().panels;
        assert!(
            !panels.has_dock_layout(),
            "legacy session: layout stays empty"
        );
        // I campi legacy tornano identici al parsing (niente sync al load).
        assert_eq!(panels.docks_open, 35);
        assert_eq!(panels.docks_right, 34);
        assert_eq!(panels.bottom_tab, 3);
        assert!(panels.bottom_open && panels.right_open);

        let order = [2usize, 0, 1, 3, 4, 5, 6, 7, 8, 9, 10, 11];
        panels.migrate_legacy(&order, DockArea::Right);
        assert!(panels.has_dock_layout());
        assert_every_panel_once(&panels);

        let left = &panels.dock_layout.areas[DockArea::Left.index()];
        assert_eq!(left.groups.len(), 1);
        assert_eq!(left.groups[0].panels, vec![2, 0, 3, 4, 6, 7, 8, 9, 10, 11]);
        // Primo aperto a sinistra nell'ordine dato: 0, in posizione 1.
        assert_eq!(left.groups[0].active, 1);
        assert_eq!(left.size, 300);

        let right = &panels.dock_layout.areas[DockArea::Right.index()];
        assert_eq!(right.groups.len(), 2);
        assert_eq!(right.groups[0].panels, vec![1, 5]);
        assert_eq!(right.groups[0].active, 0);
        assert_eq!(right.size, 260);
        assert_eq!(right.groups[1].panels, vec![PANEL_PREVIEW]);

        let bottom = &panels.dock_layout.areas[DockArea::Bottom.index()];
        assert_eq!(bottom.groups.len(), 1);
        assert_eq!(bottom.groups[0].panels, BOTTOM_PANELS.to_vec());
        // bottom_tab 3 -> pannello 14 -> indice 1.
        assert_eq!(bottom.groups[0].active, 1);
        assert_eq!(bottom.size, 200);
        assert!(
            panels.dock_layout.areas[DockArea::Top.index()]
                .groups
                .is_empty()
        );

        let expected_open =
            35u32 | (1u32 << PANEL_PREVIEW) | (1u32 << 13) | (1u32 << 14) | (1u32 << 15);
        assert_eq!(panels.dock_layout.open, expected_open);
        assert!(panels.panel_open(0) && panels.panel_open(1) && panels.panel_open(5));
        assert!(panels.panel_open(PANEL_PREVIEW) && panels.panel_open(14));
        assert!(!panels.panel_open(2) && !panels.panel_open(16));

        assert_eq!(panels.panel_location(0), Some((DockArea::Left, 0, 1)));
        assert_eq!(panels.panel_location(5), Some((DockArea::Right, 0, 1)));
        assert_eq!(
            panels.panel_location(PANEL_PREVIEW),
            Some((DockArea::Right, 1, 0))
        );
        assert_eq!(panels.panel_location(18), Some((DockArea::Bottom, 0, 5)));

        // Mirror legacy riallineato senza perdita.
        assert_eq!(panels.docks_open, 35);
        assert_eq!(panels.docks_right, 34);
        assert_eq!(panels.left_width, 300);
        assert_eq!(panels.docks_right_width, 260);
        assert_eq!(panels.bottom_height, 200);
        assert_eq!(panels.right_width, 480);
        assert!(panels.right_open && panels.bottom_open);
        assert_eq!(panels.bottom_tab, 3);
    }

    #[test]
    fn normalize_repairs_corruption() {
        let mut panels = Panels::default();
        let legacy_before = (
            panels.docks_open,
            panels.docks_right,
            panels.bottom_tab,
            panels.bottom_open,
            panels.right_open,
        );
        // Duplicato (0 anche in Bottom), pannello fuori range, gruppo vuoto.
        panels.dock_layout.areas[DockArea::Bottom.index()].groups[0]
            .panels
            .push(0);
        panels.dock_layout.areas[DockArea::Right.index()].groups[0]
            .panels
            .push(200);
        panels.dock_layout.areas[DockArea::Top.index()]
            .groups
            .push(DockGroup {
                id: 999,
                panels: Vec::new(),
                active: 5,
                weight: 0,
            });
        // Mancante: 7 tolto dal suo gruppo.
        let left_group = &mut panels.dock_layout.areas[DockArea::Left.index()].groups[0];
        left_group.panels.retain(|panel| *panel != 7);
        // Active fuori range.
        panels.dock_layout.areas[DockArea::Left.index()].groups[0].active = 99;
        panels.dock_layout.areas[DockArea::Bottom.index()].groups[0].active = 42;

        panels.normalize();

        assert_every_panel_once(&panels);
        // `normalize` è solo strutturale: i campi legacy non si toccano.
        assert_eq!(
            (
                panels.docks_open,
                panels.docks_right,
                panels.bottom_tab,
                panels.bottom_open,
                panels.right_open,
            ),
            legacy_before
        );
        assert!(panels.dock_layout.next_group > 1);
    }

    #[test]
    fn move_panel_keeps_every_panel_exactly_once() {
        let mut panels = Panels::default();
        let left_id = panels.dock_layout.areas[DockArea::Left.index()].groups[0].id;
        let bottom_id = panels.dock_layout.areas[DockArea::Bottom.index()].groups[0].id;

        // Nuovo gruppo in un'area (Right), pannello da solo e attivo.
        panels.move_panel(0, DockArea::Right, None, 0);
        assert_every_panel_once(&panels);
        let (area, group_index, tab) = panels.panel_location(0).unwrap();
        assert_eq!(area, DockArea::Right);
        let group = &panels.dock_layout.areas[area.index()].groups[group_index];
        assert_eq!(group.panels, vec![0]);
        assert_eq!(group.active, tab);

        // Anteprima in Top, nuovo gruppo.
        panels.move_panel(PANEL_PREVIEW, DockArea::Top, None, 0);
        assert_every_panel_once(&panels);
        assert_eq!(
            panels.panel_location(PANEL_PREVIEW).unwrap().0,
            DockArea::Top
        );

        // Inserimento in un gruppo esistente di un'altra area, in posizione 1.
        panels.move_panel(2, DockArea::Bottom, Some(bottom_id), 1);
        assert_every_panel_once(&panels);
        let bottom_group = panels.dock_layout.areas[DockArea::Bottom.index()]
            .groups
            .iter()
            .find(|group| group.id == bottom_id)
            .unwrap();
        assert_eq!(bottom_group.panels[1], 2);
        assert_eq!(bottom_group.active, 1);

        // Spostamento in testa al gruppo sinistro esistente.
        panels.move_panel(13, DockArea::Left, Some(left_id), 0);
        assert_every_panel_once(&panels);
        let left_group = panels.dock_layout.areas[DockArea::Left.index()]
            .groups
            .iter()
            .find(|group| group.id == left_id)
            .unwrap();
        assert_eq!(left_group.panels[0], 13);
        assert_eq!(left_group.active, 0);

        // `new_group` esplicito: anche qui invariante intatta.
        panels.new_group(DockArea::Top, 18);
        assert_every_panel_once(&panels);
        let (area, group_index, _) = panels.panel_location(18).unwrap();
        assert_eq!(area, DockArea::Top);
        assert_eq!(
            panels.dock_layout.areas[area.index()].groups[group_index].panels,
            vec![18]
        );
    }

    #[test]
    fn set_dock_side_relocates_only_with_layout() {
        // Senza layout (sessione legacy): solo il bit legacy cambia.
        let old = br#"{"schema":1,"tabs":[],"panels":{"docks_right":2}}"#;
        let mut legacy = Workspace::from_json(old).unwrap().panels;
        assert!(!legacy.has_dock_layout());
        legacy.set_dock_side(0, true);
        assert!(legacy.dock_on_right(0));
        assert!(!legacy.has_dock_layout());
        assert_eq!(legacy.panel_location(0), None);

        // Con layout: il pannello cambia area e resta membro unico.
        let mut panels = Panels::default();
        assert_eq!(panels.panel_location(0).unwrap().0, DockArea::Left);
        panels.set_dock_side(0, true);
        assert!(panels.dock_on_right(0));
        assert_eq!(panels.panel_location(0).unwrap().0, DockArea::Right);
        assert_every_panel_once(&panels);
        panels.set_dock(0, true);
        assert!(panels.dock_open(0) && panels.panel_open(0));
        panels.set_dock_side(0, false);
        assert!(!panels.dock_on_right(0));
        assert_eq!(panels.panel_location(0).unwrap().0, DockArea::Left);
        assert_every_panel_once(&panels);
    }
}
