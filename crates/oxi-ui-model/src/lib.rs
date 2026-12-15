//! Modello UI di MIRAGGIO (unità U1): tab, ordine MRU e flusso di chiusura.
//!
//! Crate Rust puro, sincrono, senza toolkit grafico, senza PyO3 e senza I/O.
//! Il frontend invia [`Command`] a [`Model::apply`], riceve [`Event`] una
//! tantum e legge lo stato osservabile da [`Model::snapshot`].
//!
//! Oracolo: `ui/tab_manager.py` della 2.3.0 (`new_tab`, `_on_close_requested`,
//! `_close_tab_at`, `close_other_tabs`, `close_all_tabs`, `_on_current_changed`,
//! `mru_widgets`) e `ui/main_window.py::open_files` (path già aperto → attiva).
//!
//! Il contratto non impegna formati utente (D-01) né il modello del buffer
//! (D-03): nessuna serializzazione, nessun testo, solo identità e stato dei tab.
#![forbid(unsafe_code)]

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Identificatore di un tab: monotono, mai riusato nella vita del modello.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TabId(pub u64);

/// Numero di sequenza dello snapshot: +1 a ogni snapshot con qualche modifica.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct SnapshotSeq(pub u64);

/// Politica per i tab con modifiche non salvate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnsavedPolicy {
    /// Chiede conferma con [`Event::ConfirmClose`] (= `QMessageBox` della 2.3.0).
    Ask,
    /// Chiude senza chiedere.
    Discard,
}

/// Risposta del frontend a [`Event::ConfirmClose`].
///
/// "Save" arriverà con il salvataggio dei documenti (U11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseReply {
    Discard,
    Cancel,
    /// Salva prima di chiudere. Il modello non salva nulla: il
    /// desktop intercetta questa risposta, salva la scheda e poi
    /// risolve con `Discard`; se arriva qui, è trattata come
    /// `Discard` (il chiamante ha dichiarato di aver salvato).
    Save,
}

/// Comandi in ingresso.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Nuovo documento senza nome (`Ctrl+N`, `TabManager.new_tab()`).
    NewUntitled,
    /// `MainWindow.open_files`: un path già aperto attiva il suo tab, gli altri
    /// creano un tab ed emettono [`Event::LoadRequested`]. Il confronto è
    /// esatto: la canonicalizzazione (`Path.resolve()`) è I/O e spetta al runtime.
    OpenPaths(Vec<PathBuf>),
    ActivateTab(TabId),
    /// Attiva l'n-esimo tab in ordine MRU (0 = corrente, 1 = `Ctrl+Tab`).
    ActivateMru(usize),
    /// Riordino delle schede trascinando (la corrente non cambia).
    MoveTab {
        tab: TabId,
        index: usize,
    },
    /// Stato "modificato" del documento. Provvisorio: finché non esiste
    /// l'editing nel modello (U6) lo imposta il chiamante.
    SetModified {
        tab: TabId,
        modified: bool,
    },
    /// Il documento è stato salvato con un nuovo nome: aggiorna path e titolo.
    SetPath {
        tab: TabId,
        path: PathBuf,
    },
    /// `_on_close_requested`: chiude un tab senza attivarlo.
    CloseTab {
        tab: TabId,
        unsaved: UnsavedPolicy,
    },
    /// `close_other_tabs`: dall'ultimo al primo, saltando `keep`, che torna
    /// corrente alla fine (anche dopo un annullamento).
    CloseOthers {
        keep: TabId,
        unsaved: UnsavedPolicy,
    },
    /// `close_all_tabs`: dall'ultimo al primo, si ferma al primo annullamento.
    CloseAll {
        unsaved: UnsavedPolicy,
    },
    /// Risposta a [`Event::ConfirmClose`] per il tab indicato.
    ResolveClose {
        tab: TabId,
        reply: CloseReply,
    },
}

/// Notifiche una tantum; lo stato sta nello [`Snapshot`].
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Il runtime deve leggere `path` e consegnarne il contenuto al tab.
    LoadRequested { tab: TabId, path: PathBuf },
    /// Un tab con modifiche chiede Save/Discard/Cancel; il modello resta in
    /// attesa di [`Command::ResolveClose`] e ignora gli altri comandi
    /// (come il dialogo modale della 2.3.0).
    ConfirmClose { tab: TabId },
    /// Un tab è stato chiuso (= segnale `tab_closed`).
    TabClosed { tab: TabId },
    /// Esito di una richiesta di chiusura (singola, altri o tutti):
    /// `completed == false` se l'utente ha annullato (= `return False`).
    CloseFinished { completed: bool },
}

/// Titolo di un tab; la UI traduce `Untitled` e aggiunge `"* "` se modificato.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabTitle {
    Untitled,
    Name(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabSummary {
    pub id: TabId,
    pub title: TabTitle,
    /// Tooltip = path completo (`setTabToolTip(str(path))`).
    pub path: Option<PathBuf>,
    pub modified: bool,
}

/// Contatori per sezione: crescono solo quando la sezione cambia davvero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Versions {
    /// Elenco, ordine, titoli e stato "modificato" dei tab.
    pub tabs: u64,
    /// Tab attivo e ordine MRU.
    pub mru: u64,
    /// Conferma di chiusura in attesa.
    pub close: u64,
}

/// Stato osservabile, immutabile e condivisibile tra thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub seq: SnapshotSeq,
    pub versions: Versions,
    /// Ordine visivo.
    pub tabs: Arc<[TabSummary]>,
    pub active: Option<TabId>,
    /// `mru_widgets()`: corrente in testa, poi i tab mai attivati in ordine di tab.
    pub mru: Arc<[TabId]>,
    /// Tab per cui è in corso [`Event::ConfirmClose`].
    pub pending_close: Option<TabId>,
}

/// Opzioni del modello.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// `TabManager._keep_empty_tab`: `True` nella finestra principale, quindi
    /// chiudere l'ultimo tab ne crea uno vuoto.
    pub keep_empty_tab: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            keep_empty_tab: true,
        }
    }
}

#[derive(Debug, Clone)]
struct Tab {
    id: TabId,
    path: Option<PathBuf>,
    modified: bool,
}

#[derive(Debug)]
struct PendingClose {
    /// Tab ancora da chiudere, nell'ordine di richiesta.
    queue: VecDeque<TabId>,
    unsaved: UnsavedPolicy,
    /// Per `CloseOthers`: tab da riattivare alla fine o all'annullamento.
    restore: Option<TabId>,
    /// Tab di cui si attende la risposta.
    awaiting: Option<TabId>,
    /// Ogni tab viene reso corrente prima della richiesta (`close_*_tabs`).
    activate_each: bool,
}

/// Il modello. Non è `Clone`: c'è un solo proprietario dello stato.
#[derive(Debug)]
pub struct Model {
    options: Options,
    next_id: u64,
    tabs: Vec<Tab>,
    active: Option<TabId>,
    /// Solo i tab attivati almeno una volta, il più recente in testa.
    mru: Vec<TabId>,
    pending: Option<PendingClose>,
    snapshot: Arc<Snapshot>,
}

impl Default for Model {
    fn default() -> Self {
        Self::new(Options::default())
    }
}

impl Model {
    /// Modello vuoto (nessun tab): il frontend decide se aprire un tab
    /// iniziale con [`Command::NewUntitled`].
    pub fn new(options: Options) -> Self {
        let mut model = Self {
            options,
            next_id: 1,
            tabs: Vec::new(),
            active: None,
            mru: Vec::new(),
            pending: None,
            snapshot: Arc::new(Snapshot {
                seq: SnapshotSeq(0),
                versions: Versions::default(),
                tabs: Arc::from(Vec::new()),
                active: None,
                mru: Arc::from(Vec::new()),
                pending_close: None,
            }),
        };
        model.snapshot = Arc::new(model.build_snapshot(SnapshotSeq(0), Versions::default()));
        model
    }

    /// Ultimo snapshot pubblicato. Costo O(1).
    pub fn snapshot(&self) -> Arc<Snapshot> {
        Arc::clone(&self.snapshot)
    }

    /// Applica un comando e restituisce gli eventi prodotti.
    pub fn apply(&mut self, command: Command) -> Vec<Event> {
        let mut events = Vec::new();
        if self.pending.as_ref().is_some_and(|p| p.awaiting.is_some()) {
            // Dialogo modale aperto: passa solo la risposta, più la
            // sincronizzazione del salvataggio innescato dalla risposta
            // stessa (`SetModified`/`SetPath` della scheda in conferma):
            // senza, chi salva dalla conferma scriverebbe su disco ma
            // il modello vedrebbe ancora la scheda modificata/senza
            // percorso. Navigazione e aperture restano bloccate.
            match &command {
                Command::ResolveClose { tab, reply } => {
                    let (tab, reply) = (*tab, *reply);
                    self.resolve_close(tab, reply, &mut events);
                }
                Command::SetModified { .. } | Command::SetPath { .. } => {
                    self.dispatch(command, &mut events);
                }
                _ => {}
            }
        } else {
            self.dispatch(command, &mut events);
        }
        self.publish();
        events
    }

    fn dispatch(&mut self, command: Command, events: &mut Vec<Event>) {
        match command {
            Command::NewUntitled => {
                self.new_tab(None);
            }
            Command::OpenPaths(paths) => {
                for path in paths {
                    if let Some(id) = self.find_by_path(&path) {
                        self.activate(id);
                    } else {
                        let id = self.new_tab(Some(path.clone()));
                        events.push(Event::LoadRequested { tab: id, path });
                    }
                }
            }
            Command::ActivateTab(tab) => {
                if self.index_of(tab).is_some() {
                    self.activate(tab);
                }
            }
            Command::ActivateMru(n) => {
                if let Some(&tab) = self.mru_order().get(n) {
                    self.activate(tab);
                }
            }
            Command::MoveTab { tab, index } => {
                if let Some(from) = self.index_of(tab) {
                    let moved = self.tabs.remove(from);
                    self.tabs.insert(index.min(self.tabs.len()), moved);
                }
            }
            Command::SetModified { tab, modified } => {
                if let Some(i) = self.index_of(tab) {
                    self.tabs[i].modified = modified;
                }
            }
            Command::SetPath { tab, path } => {
                if let Some(i) = self.index_of(tab) {
                    self.tabs[i].path = Some(path);
                }
            }
            Command::CloseTab { tab, unsaved } => {
                if self.index_of(tab).is_some() {
                    self.start_close(vec![tab], unsaved, None, false, events);
                } else {
                    // `index < 0` → `return False`.
                    events.push(Event::CloseFinished { completed: false });
                }
            }
            Command::CloseOthers { keep, unsaved } => {
                // `current = self.currentWidget()`: si assume che `keep` sia il
                // corrente; se non esiste, si chiude tutto come la 2.3.0 con
                // `current is None`.
                let restore = self.index_of(keep).map(|_| keep);
                let queue = self
                    .tabs
                    .iter()
                    .rev()
                    .map(|t| t.id)
                    .filter(|&id| Some(id) != restore)
                    .collect();
                self.start_close(queue, unsaved, restore, true, events);
            }
            Command::CloseAll { unsaved } => {
                let queue = self.tabs.iter().rev().map(|t| t.id).collect();
                self.start_close(queue, unsaved, None, true, events);
            }
            Command::ResolveClose { .. } => {
                // Nessuna conferma in attesa: ignorato.
            }
        }
    }

    // ── Tab ─────────────────────────────────────────────────────────────────

    fn new_tab(&mut self, path: Option<PathBuf>) -> TabId {
        let id = TabId(self.next_id);
        self.next_id += 1;
        self.tabs.push(Tab {
            id,
            path,
            modified: false,
        });
        self.activate(id);
        id
    }

    fn index_of(&self, tab: TabId) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == tab)
    }

    fn find_by_path(&self, path: &Path) -> Option<TabId> {
        self.tabs
            .iter()
            .find(|t| t.path.as_deref() == Some(path))
            .map(|t| t.id)
    }

    /// `setCurrentIndex` + `_on_current_changed`: nessun effetto se il tab è
    /// già corrente (Qt non emette `currentChanged`).
    fn activate(&mut self, tab: TabId) {
        if self.active == Some(tab) {
            return;
        }
        self.active = Some(tab);
        self.mru.retain(|&t| t != tab);
        self.mru.insert(0, tab);
    }

    /// `mru_widgets()`.
    fn mru_order(&self) -> Vec<TabId> {
        let mut order = self.mru.clone();
        order.extend(
            self.tabs
                .iter()
                .map(|t| t.id)
                .filter(|id| !self.mru.contains(id)),
        );
        order
    }

    /// `_close_tab_at` + `QTabBar::removeTab` (`SelectRightTab`, il default Qt).
    fn remove_tab(&mut self, tab: TabId, events: &mut Vec<Event>) {
        let Some(index) = self.index_of(tab) else {
            return;
        };
        self.mru.retain(|&t| t != tab);
        self.tabs.remove(index);
        events.push(Event::TabClosed { tab });
        if self.active == Some(tab) {
            self.active = None;
            if !self.tabs.is_empty() {
                let next = self.tabs[index.min(self.tabs.len() - 1)].id;
                self.activate(next);
            }
        }
        if self.tabs.is_empty() && self.options.keep_empty_tab {
            self.new_tab(None);
        }
    }

    // ── Chiusura ─────────────────────────────────────────────────────────────

    fn start_close(
        &mut self,
        queue: Vec<TabId>,
        unsaved: UnsavedPolicy,
        restore: Option<TabId>,
        activate_each: bool,
        events: &mut Vec<Event>,
    ) {
        self.pending = Some(PendingClose {
            queue: queue.into(),
            unsaved,
            restore,
            awaiting: None,
            activate_each,
        });
        self.continue_close(events);
    }

    /// Avanza la coda finché non serve una conferma o la coda è vuota.
    fn continue_close(&mut self, events: &mut Vec<Event>) {
        loop {
            let Some(pending) = self.pending.as_mut() else {
                return;
            };
            let Some(tab) = pending.queue.pop_front() else {
                self.finish_close(true, events);
                return;
            };
            let (unsaved, activate_each) = (pending.unsaved, pending.activate_each);
            let Some(index) = self.index_of(tab) else {
                continue; // `if index >= 0`
            };
            if activate_each {
                self.activate(tab);
            }
            if self.tabs[index].modified && unsaved == UnsavedPolicy::Ask {
                if let Some(p) = self.pending.as_mut() {
                    p.awaiting = Some(tab);
                }
                events.push(Event::ConfirmClose { tab });
                return;
            }
            self.remove_tab(tab, events);
        }
    }

    fn resolve_close(&mut self, tab: TabId, reply: CloseReply, events: &mut Vec<Event>) {
        let Some(pending) = self.pending.as_mut() else {
            return;
        };
        if pending.awaiting != Some(tab) {
            return;
        }
        pending.awaiting = None;
        match reply {
            CloseReply::Discard | CloseReply::Save => {
                self.remove_tab(tab, events);
                self.continue_close(events);
            }
            CloseReply::Cancel => self.finish_close(false, events),
        }
    }

    fn finish_close(&mut self, completed: bool, events: &mut Vec<Event>) {
        let restore = self.pending.take().and_then(|p| p.restore);
        if let Some(keep) = restore.filter(|&k| self.index_of(k).is_some()) {
            self.activate(keep);
        }
        events.push(Event::CloseFinished { completed });
    }

    // ── Snapshot ─────────────────────────────────────────────────────────────

    fn build_snapshot(&self, seq: SnapshotSeq, versions: Versions) -> Snapshot {
        Snapshot {
            seq,
            versions,
            tabs: self
                .tabs
                .iter()
                .map(|t| TabSummary {
                    id: t.id,
                    title: match &t.path {
                        None => TabTitle::Untitled,
                        Some(p) => TabTitle::Name(
                            p.file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_default(),
                        ),
                    },
                    path: t.path.clone(),
                    modified: t.modified,
                })
                .collect(),
            active: self.active,
            mru: self.mru_order().into(),
            pending_close: self.pending.as_ref().and_then(|p| p.awaiting),
        }
    }

    /// Ricostruisce lo snapshot e incrementa solo le versioni delle sezioni
    /// cambiate; se nulla è cambiato lo snapshot resta lo stesso `Arc`.
    fn publish(&mut self) {
        let old = &self.snapshot;
        let mut next = self.build_snapshot(old.seq, old.versions);
        let mut changed = false;
        if next.tabs != old.tabs {
            next.versions.tabs += 1;
            changed = true;
        }
        if next.active != old.active || next.mru != old.mru {
            next.versions.mru += 1;
            changed = true;
        }
        if next.pending_close != old.pending_close {
            next.versions.close += 1;
            changed = true;
        }
        if changed {
            next.seq = SnapshotSeq(old.seq.0 + 1);
            self.snapshot = Arc::new(next);
        }
    }
}

#[cfg(test)]
mod tests;
