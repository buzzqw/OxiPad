//! Ripristino dopo un arresto anomalo (punto 8 di oxi-note).
//!
//! Ogni [`INTERVAL`] secondi, se un buffer modificato o senza nome è
//! cambiato dall'ultima scrittura, il contenuto di tutti i buffer non
//! salvati va in `recovery.json` (stesso formato della sessione, scrittura
//! atomica). Un'uscita regolare cancella il file: se all'avvio c'è
//! ancora, l'ultima esecuzione è finita male e l'utente sceglie se
//! ripristinare quei buffer. «Scarta» non cancella: il file diventa
//! `recovery.prev.json`, recuperabile a mano.
//!
//! Indipendente dall'autobackup (`file/autobackup_*`, spento di serie):
//! questo è acceso di serie (`file/crash_recovery`), copre anche i buffer
//! senza nome e non scrive accanto ai file dell'utente. I documenti a
//! pezzi oltre [`MAX_PIECEWISE_BYTES`] non vengono copiati (gigabyte
//! ogni 30 s): se ne salvano le differenze dal file su disco, valide
//! finché il file non cambia.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use oxi_session::{UnsavedContent, Workspace};
use oxi_ui_model::{Command, TabId, UnsavedPolicy};

use crate::{State, paths};

/// Intervallo minimo tra due scritture.
pub(crate) const INTERVAL: Duration = Duration::from_secs(30);

/// Margine sul controllo dell'intervallo: il timer da [`INTERVAL`] può
/// scattare un istante prima, e saltare quel giro raddoppierebbe l'attesa.
const TIMER_SLACK: Duration = Duration::from_secs(2);

/// Data e dimensione che identificano la versione di un file.
pub(crate) fn file_stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let meta = fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

pub(crate) fn stamp_ns(time: SystemTime) -> u64 {
    time.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos() as u64)
}

/// Dimensione massima di un documento a pezzi incluso per intero nelle
/// copie, e del testo modificato di uno più grande.
pub(crate) const MAX_PIECEWISE_BYTES: usize = oxi_editor::MAPPED_SNAPSHOT_MIN_BYTES;

pub(crate) fn path() -> PathBuf {
    match paths::instance_suffix() {
        Some(suffix) => {
            paths::data_dir().join(format!("recovery-{}.json", suffix.to_string_lossy()))
        }
        None => paths::data_dir().join("recovery.json"),
    }
}

fn previous_path() -> PathBuf {
    match paths::instance_suffix() {
        Some(suffix) => {
            paths::data_dir().join(format!("recovery-{}.prev.json", suffix.to_string_lossy()))
        }
        None => paths::data_dir().join("recovery.prev.json"),
    }
}

/// Buffer da offrire all'avvio: quelli lasciati da un'esecuzione finita
/// male. `None` se non ce ne sono o il file è illeggibile.
pub(crate) fn pending() -> Option<Vec<UnsavedContent>> {
    let bytes = fs::read(path()).ok()?;
    let workspace = Workspace::from_json(&bytes).ok()?;
    (!workspace.unsaved.is_empty()).then_some(workspace.unsaved)
}

/// Ordine delle operazioni sul file di ripristino: le scritture del
/// tick girano su un thread, e una scrittura vecchia non deve
/// sovrascrivere una più recente né ricreare il file dopo `clear`.
static NEXT_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// Ultima operazione applicata per file (i test paralleli hanno ognuno
/// la propria home).
static APPLIED_SEQ: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<PathBuf, u64>>> =
    std::sync::LazyLock::new(Default::default);

fn next_seq() -> u64 {
    NEXT_SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1
}

/// Esegue `operation` su `target` solo se `seq` è più recente
/// dell'ultima operazione applicata a quel file.
fn apply_in_order(target: &Path, seq: u64, operation: impl FnOnce()) {
    let mut applied = APPLIED_SEQ
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let last = applied.entry(target.to_path_buf()).or_insert(0);
    if seq > *last {
        operation();
        *last = seq;
    }
}

/// Uscita regolare: niente da ripristinare al prossimo avvio.
pub(crate) fn clear() {
    let target = path();
    apply_in_order(&target, next_seq(), || {
        let _ = fs::remove_file(&target);
    });
}

/// L'utente ha rifiutato il ripristino: il file resta come copia.
pub(crate) fn set_aside() {
    let target = path();
    apply_in_order(&target, next_seq(), || {
        let _ = fs::rename(&target, previous_path());
    });
}

/// Impronta dei buffer non salvati: cambia a ogni modifica, apertura o
/// chiusura di uno di essi.
fn fingerprint(state: &State) -> u64 {
    let snapshot = state.model.snapshot();
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for tab in snapshot
        .tabs
        .iter()
        .filter(|tab| tab.modified || tab.path.is_none())
    {
        let revision = state.documents.get(&tab.id).map_or(0, |e| e.revision());
        for value in [tab.id.0, revision] {
            hash = (hash ^ value).wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
}

fn write_atomic(target: &Path, json: &str) -> std::io::Result<()> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let temporary = target.with_extension(format!("tmp-{}-{serial}", std::process::id()));
    let result = (|| {
        // I buffer non salvati sono dati privati: file 0600 creato in
        // esclusiva (niente link simbolici preesistenti).
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        file.write_all(json.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, target)?;
        oxi_build::temp::sync_parent_dir(target);
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// Chiamata dal timer di ripristino e dal tick generale.
pub(crate) fn tick(state: &mut State) {
    if !state.settings.crash_recovery() || state.recovery_offer.is_some() {
        return;
    }
    if state
        .last_recovery_write
        .is_some_and(|last| last.elapsed() < INTERVAL - TIMER_SLACK)
    {
        return;
    }
    let print = fingerprint(state);
    if state.recovery_fingerprint == Some(print) {
        return;
    }
    // Serializzazione JSON e `sync_all` fuori dal thread UI: prima
    // ogni 30 s di modifiche costavano un fsync sincrono.
    write_in_background(state);
    state.recovery_fingerprint = Some(print);
    state.last_recovery_write = Some(Instant::now());
}

/// Scrive subito lo stato dei buffer non salvati (o cancella il file se
/// non ce ne sono).
#[cfg(test)]
pub(crate) fn write_now(state: &State) {
    if let Some((seq, target, workspace)) = prepare(state) {
        apply_in_order(&target, seq, || {
            let _ = write_atomic(&target, &workspace.to_json());
        });
    }
}

/// Come [`write_now`], ma serializza e scrive su un thread.
fn write_in_background(state: &State) {
    let Some((seq, target, workspace)) = prepare(state) else {
        return;
    };
    let spawned = std::thread::Builder::new()
        .name("oxipad-recovery".to_string())
        .spawn(move || {
            apply_in_order(&target, seq, || {
                let _ = write_atomic(&target, &workspace.to_json());
            });
        });
    // Thread non avviabile (risorse esaurite): questa copia salta; la
    // prossima modifica cambia l'impronta e il tick ci riprova.
    drop(spawned);
}

/// Copia dei buffer da salvare (sul thread UI) con il suo numero
/// d'ordine; `None` se non c'è nulla da salvare (file cancellato).
fn prepare(state: &State) -> Option<(u64, PathBuf, Workspace)> {
    let mut unsaved = state.unsaved_contents(true);
    // Un «Senza nome» vuoto non è un dato da recuperare.
    unsaved.retain(|buffer| buffer.path.is_some() || !buffer.content.is_empty());
    if unsaved.is_empty() {
        clear();
        return None;
    }
    let workspace = Workspace {
        unsaved,
        ..Workspace::new()
    };
    Some((next_seq(), path(), workspace))
}

/// «Ripristina»: i buffer non salvati riletti dalla sessione all'avvio
/// sono più vecchi di quelli del file di ripristino, che li contiene già:
/// vengono sostituiti invece che duplicati.
pub(crate) fn accept(state: &mut State) {
    let Some(buffers) = state.recovery_offer.take() else {
        return;
    };
    let stale: Vec<TabId> = std::mem::take(&mut state.startup_untitled);
    let open: Vec<TabId> = state.model.snapshot().tabs.iter().map(|t| t.id).collect();
    for tab in stale.into_iter().filter(|tab| open.contains(tab)) {
        state.documents.remove(&tab);
        state.doc_stats.remove(&tab);
        state.model.apply(Command::CloseTab {
            tab,
            unsaved: UnsavedPolicy::Discard,
        });
    }
    let restored = state.restore_buffers(&buffers);
    if let Some(tab) = restored.last() {
        state.model.apply(Command::ActivateTab(*tab));
    }
    set_aside();
    state.status = format!("Ripristinati {} documenti non salvati", buffers.len());
}

/// «Scarta»: si riparte dalla sessione normale.
pub(crate) fn decline(state: &mut State) {
    state.recovery_offer = None;
    set_aside();
    state.status = "Ripristino scartato: copia in recovery.prev.json".to_string();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_replaces_and_leaves_no_temporary() {
        let dir = std::env::temp_dir().join(format!("oxipad-recovery-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join("recovery.json");
        write_atomic(&target, "{\"a\":1}").unwrap();
        write_atomic(&target, "{\"a\":2}").unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "{\"a\":2}");
        let names: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(names.len(), 1, "temporanei rimasti: {names:?}");
        let _ = fs::remove_dir_all(&dir);
    }
}
