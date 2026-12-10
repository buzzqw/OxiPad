//! Strumentazione per il benchmark end-to-end della digitazione.
//!
//! Attiva solo con `OXIPAD_UI_BENCH=1`; in produzione [`enabled`] legge una
//! `OnceLock` e ogni punto di misura è un ramo su `false`. Il file di uscita
//! (`OXIPAD_UI_BENCH_OUT`) riceve una riga CSV per ogni tasto misurato:
//!
//! ```text
//! seq,latency_ms,update_ms,view_ms,draw_ms,minimap_ms,menus_ms,
//! menus_calls,menus_builds,outline_refreshes,preview_refreshes,
//! mouse_events,coalesced,mouse_events_total,menus_calls_total,
//! menus_builds_total,outline_refreshes_total,preview_refreshes_total
//! ```
//!
//! La riga viene scritta alla fine del `draw` del canvas dell'editor, nello
//! stesso frame del tasto: `latency_ms` è quindi «tasto → fine disegno
//! dell'editor» e include `update`, `view`, layout e disegno. Non include il
//! `present` (la copia del buffer a schermo), che iced 0.14 non espone.
//!
//! Il vecchio benchmark P2 misurava solo `update`: questi numeri non sono
//! confrontabili con i suoi.

use std::cell::RefCell;
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::Instant;

const HEADER: &str = "seq,latency_ms,update_ms,view_ms,draw_ms,minimap_ms,menus_ms,menus_calls,menus_builds,outline_refreshes,preview_refreshes,mouse_events,coalesced,mouse_events_total,menus_calls_total,menus_builds_total,outline_refreshes_total,preview_refreshes_total\n";

/// `true` se il benchmark UI è richiesto.
pub fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("OXIPAD_UI_BENCH").is_some())
}

#[inline]
fn debug_enabled() -> bool {
    static DEBUG: OnceLock<bool> = OnceLock::new();
    *DEBUG.get_or_init(|| std::env::var_os("OXIPAD_UI_BENCH_DEBUG").is_some())
}

fn env_flag(name: &'static str) -> bool {
    std::env::var_os(name).is_some()
}

/// Solo per l'A/B del benchmark: disattiva il debounce di outline/anteprima.
pub fn panel_debounce_disabled() -> bool {
    static DISABLED: OnceLock<bool> = OnceLock::new();
    *DISABLED.get_or_init(|| env_flag("OXIPAD_UI_BENCH_NO_DEBOUNCE"))
}

#[derive(Default)]
struct State {
    writer: Option<BufWriter<File>>,
    key_start: Option<Instant>,
    update_ms: f64,
    view_ms: f64,
    draw_ms: f64,
    /// Ultima minimappa disegnata: viene attribuita al campione successivo
    /// perché il canvas della minimappa viene dopo quello dell'editor.
    minimap_pending_ms: f64,
    minimap_active: bool,
    menus_ms: f64,
    menus_calls: u32,
    menus_builds: u32,
    outline_refreshes: u32,
    preview_refreshes: u32,
    coalesced: u32,
    seq: u64,
    menus_calls_total: u64,
    menus_builds_total: u64,
    outline_refreshes_total: u64,
    preview_refreshes_total: u64,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

// I callback delle subscription (`listen_raw`) possono girare su un thread del
// pool: i contatori mouse sono globali, non thread-local.
static MOUSE_PENDING: AtomicBool = AtomicBool::new(false);
static MOUSE_EVENTS: AtomicU32 = AtomicU32::new(0);
static MOUSE_EVENTS_TOTAL: AtomicU64 = AtomicU64::new(0);

fn state(f: impl FnOnce(&mut State)) {
    STATE.with(|state| f(&mut state.borrow_mut()));
}

fn elapsed_ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

fn writer(state: &mut State) -> &mut BufWriter<File> {
    state.writer.get_or_insert_with(|| {
        let path = std::env::var_os("OXIPAD_UI_BENCH_OUT")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("oxipad-ui-bench.csv"));
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .expect("apre il file del benchmark UI");
        let empty = file.metadata().map(|meta| meta.len() == 0).unwrap_or(true);
        let mut writer = BufWriter::new(file);
        if empty {
            let _ = writer.write_all(HEADER.as_bytes());
        }
        writer
    })
}

/// Inizio di un tasto: resetta i contatori della misura.
pub fn key_begin() {
    if !enabled() {
        return;
    }
    if debug_enabled() {
        eprintln!("[ui-bench] key_begin");
    }
    state(|state| {
        if state.key_start.is_some() {
            state.coalesced += 1;
        }
        state.key_start = Some(Instant::now());
        state.update_ms = 0.0;
        state.view_ms = 0.0;
        state.draw_ms = 0.0;
        state.minimap_active = true;
        state.menus_ms = 0.0;
        state.menus_calls = 0;
        state.menus_builds = 0;
        state.outline_refreshes = 0;
        state.preview_refreshes = 0;
        MOUSE_EVENTS.store(0, Ordering::Relaxed);
        MOUSE_PENDING.store(true, Ordering::Relaxed);
    });
}

/// `update` del tasto terminato.
pub fn key_update_done() {
    if !enabled() {
        return;
    }
    state(|state| {
        if let Some(start) = state.key_start {
            state.update_ms = elapsed_ms(start);
        }
    });
}

/// Inizio della costruzione dell'albero widget, se c'è un tasto in attesa.
pub fn view_begin() -> Option<Instant> {
    if !enabled() {
        return None;
    }
    STATE.with(|state| state.borrow().key_start.map(|_| Instant::now()))
}

pub fn view_done(start: Option<Instant>) {
    let Some(start) = start else { return };
    state(|state| state.view_ms += elapsed_ms(start));
}

/// Inizio del disegno del canvas dell'editor.
pub fn draw_begin() -> Option<Instant> {
    if !enabled() {
        return None;
    }
    STATE.with(|state| state.borrow().key_start.map(|_| Instant::now()))
}

/// Fine del disegno dell'editor: chiude il campione e scrive la riga CSV.
pub fn draw_done(start: Option<Instant>) {
    let Some(draw_start) = start else { return };
    state(|state| {
        let Some(key_start) = state.key_start else {
            return;
        };
        state.draw_ms = elapsed_ms(draw_start);
        let latency_ms = elapsed_ms(key_start);
        let minimap_ms = state.minimap_pending_ms;
        state.minimap_pending_ms = 0.0;
        state.seq += 1;
        let row = format!(
            "{},{latency_ms:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{},{},{},{},{},{},{},{},{},{},{}\n",
            state.seq,
            state.update_ms,
            state.view_ms,
            state.draw_ms,
            minimap_ms,
            state.menus_ms,
            state.menus_calls,
            state.menus_builds,
            state.outline_refreshes,
            state.preview_refreshes,
            MOUSE_EVENTS.load(Ordering::Relaxed),
            state.coalesced,
            MOUSE_EVENTS_TOTAL.load(Ordering::Relaxed),
            state.menus_calls_total,
            state.menus_builds_total,
            state.outline_refreshes_total,
            state.preview_refreshes_total,
        );
        let writer = writer(state);
        let _ = writer.write_all(row.as_bytes());
        let _ = writer.flush();
        if debug_enabled() {
            eprintln!("[ui-bench] sample {latency_ms:.3} ms");
        }
        state.key_start = None;
        state.coalesced = 0;
        MOUSE_PENDING.store(false, Ordering::Relaxed);
    });
}

/// Inizio del disegno della minimappa.
pub fn minimap_begin() -> Option<Instant> {
    if !enabled() {
        return None;
    }
    STATE.with(|state| {
        let state = state.borrow();
        state.minimap_active.then(Instant::now)
    })
}

pub fn minimap_done(start: Option<Instant>) {
    let Some(start) = start else { return };
    state(|state| {
        state.minimap_pending_ms = elapsed_ms(start);
        state.minimap_active = false;
    });
}

/// Costruzione della menubar (`State::menus`).
pub fn menus_begin() -> Option<Instant> {
    if !enabled() {
        return None;
    }
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.key_start?;
        state.menus_calls += 1;
        state.menus_calls_total += 1;
        Some(Instant::now())
    })
}

pub fn menus_built(start: Option<Instant>) {
    let Some(start) = start else { return };
    state(|state| {
        state.menus_ms += elapsed_ms(start);
        state.menus_builds += 1;
        state.menus_builds_total += 1;
    });
}

/// Ricalcolo effettivo dell'outline (non un semplice cache hit).
pub fn outline_refreshed() {
    if !enabled() {
        return;
    }
    state(|state| {
        if state.key_start.is_some() {
            state.outline_refreshes += 1;
        }
        state.outline_refreshes_total += 1;
    });
}

/// Ricalcolo effettivo dell'anteprima Markdown.
pub fn preview_refreshed() {
    if !enabled() {
        return;
    }
    state(|state| {
        if state.key_start.is_some() {
            state.preview_refreshes += 1;
        }
        state.preview_refreshes_total += 1;
    });
}

/// Evento mouse grezzo (`listen_raw`) ricevuto.
pub fn mouse_event() {
    if !enabled() {
        return;
    }
    let total = MOUSE_EVENTS_TOTAL.fetch_add(1, Ordering::Relaxed) + 1;
    if MOUSE_PENDING.load(Ordering::Relaxed) {
        MOUSE_EVENTS.fetch_add(1, Ordering::Relaxed);
    }
    if debug_enabled() {
        eprintln!("[ui-bench] mouse_event total={total}");
    }
}
