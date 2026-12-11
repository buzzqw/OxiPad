# Architettura

> L'architettura esiste per soddisfare i requisiti di `requisiti.md`, non per
> essere elegante. Dove una scelta non serve un requisito, è un costo.

---

## 1. Due architetture, non una

### Fase 0 — ibrida (mesi 0–4)

```
┌──────────────────────────────────────────────────┐
│ NotePadPQ 2.3.0 — PyQt6 / QScintilla (UI)        │
├──────────────────────────────────────────────────┤
│ Python: segnali, impostazioni, plugin, sessione  │
├──────────────────────────────────────────────────┤
│ Kernel nativi (moduli di estensione separati)    │
│  core._latex_native  core._code_native  (C++,    │
│  CONGELATI)                                      │
│  oxi_lexer  oxi_regex  oxi_latex  oxi_bibtex (Rust)  │
└──────────────────────────────────────────────────┘
```

I kernel non comunicano tra loro via FFI: sono moduli Python indipendenti, con la
stessa interfaccia delle funzioni che sostituiscono. Il fallback Python resta.

### 3.0 — core senza UI (dalla Fase 1)

```
┌────────────────────────────────────────────────────────────┐
│ Frontend:  oxi-tui (ratatui)  │  oxi-desktop (wgpu)  │  web  │
├────────────────────────────────────────────────────────────┤
│ oxi-ui-model: comandi · snapshot · eventi · keymap · temi   │
├────────────────────────────────────────────────────────────┤
│ Servizi: workspace · sessioni · build · terminale · lsp ·  │
│          git · search · preview · pdf · plugin host        │
├────────────────────────────────────────────────────────────┤
│ Motore: oxi-text · oxi-syntax · oxi-latex · oxi-encoding ·     │
│         oxi-regex · oxi-bibtex · oxi-cwl                      │
├────────────────────────────────────────────────────────────┤
│ oxi-platform: fs · watch · pty · clipboard · keyring · IPC   │
└────────────────────────────────────────────────────────────┘
```

---

## 2. Il contratto view-model

È la cosa che rende intercambiabili i frontend, e quindi la cosa che va scritta
per prima dopo `oxi-text`.

```
Frontend ──Comando──▶ Core ──▶ nuovo Snapshot ──▶ Frontend ridisegna
                          └──▶ Eventi (diagnostica, stato, progresso)
```

Regole:

- Il frontend **non** contiene stato dell'editor: contiene solo lo stato di
  presentazione (scroll, hover, fuoco).
- Un comando è un `enum` serializzabile; non un callback.
- Uno snapshot è una vista derivata e immutabile: righe visibili, span di stile,
  cursori, decorazioni, pannelli.
- Nessun ciclo di riferimento: il core non conosce il frontend.

Questo contratto è ciò che permette a TUI e desktop di condividere tutto tranne
il disegno (ADR-0003).

---

## 3. Mappa crate → requisito

| Crate | Requisiti che serve | Note |
|---|---|---|
| `oxi-text` | P2, P3, P4, S7 | offset in byte UTF-8 tipizzati; undo ad albero; mmap per file grandi |
| `oxi-encoding` | C5, S1 | `encoding_rs` + `chardetng`; BOM/EOL; salvataggio in streaming |
| `oxi-regex` | P7, S1 | `regex` lineare + `fancy-regex`; compatibilità sintassi Python |
| `oxi-latex` | P5, P6, C1 | il cuore distintivo; parser, struttura, indice incrementale |
| `oxi-bibtex`, `oxi-cwl` | C1 | parser e tabelle incorporate compresse |
| `oxi-syntax` | P2, P5 | tree-sitter + grammatiche caricate su richiesta |
| `oxi-config` | D1, D2, C5 | importatore QSettings, formato 2.x come fonte di verità (ADR-0004) |
| `oxi-session` | S7, D1 | snapshot atomico, journaling |
| `oxi-build` | C1 | variabili `${FILE}`/`$(FILE)`, diagnostiche cliccabili |
| `oxi-tui` | T5 | primo frontend |
| `oxi-ui` / `oxi-ui-model` | T1–T3, A1–A4, P1, P2 | ultimo per costruzione |
| `oxi-plugin-host` | S5, S6, D3 | WASM con permessi + JSON-RPC |
| `oxi-platform` | T1–T4, P9 | fs, watch, pty, clipboard, istanza singola |

La mappa dettagliata modulo Python → crate è in `docs/storico/miraggio-v1.md`
§4, valida nella sostanza. Le priorità, però, sono quelle di `percorso.md`.

---

## 4. Regole di costruzione

1. **Un kernel = un modulo di estensione = un crate.** In Fase 0 ogni kernel è
   un crate autonomo con binding PyO3; in 3.0 lo stesso crate perde il binding e
   guadagna un frontend. Nessuna riscrittura.
2. **Il C++ è congelato.** `native/*.cpp` non si tocca, non si estende, non si
   riscrive finché non c'è un motivo misurato.
3. **Niente copia-incolla dal Python.** Si porta il comportamento (verificato
   dai test), non il testo: è un requisito metodologico, non solo di licenza.
4. **Unità interne**: solo offset in byte UTF-8 avvolti in newtype. Mai `usize`
   nudi nelle API.
5. **Il core del buffer è sincrono.** L'async serve ai bordi (I/O, rete,
   processi), non al modello del testo.
6. **Niente stato distribuito nei widget.** Stato centralizzato, viste derivate.
7. **Dipendenze pesanti dietro feature Cargo.** L'avvio non le paga.
8. **Licenza unica**: Apache-2.0. Ogni dipendenza deve essere compatibile con
   l'allowlist di `cargo-deny`: `Apache-2.0, MIT, BSD-2-Clause, BSD-3-Clause,
   ISC, Zlib, Unicode-3.0, MPL-2.0`. Niente GPL/AGPL/LGPL statica nel binario.
9. **`unsafe` solo in `oxi-platform`, nel renderer e nei binding FFI**, con
   `// SAFETY:` e un test. I crate parser hanno `#![forbid(unsafe_code)]`.

---

## 5. Cose che non si costruiscono

- Un sistema generico signal/slot con callback (`Box<dyn Fn>`): produce cicli e
  problemi di lifetime.
- `Rc<RefCell<>>` diffusi: si usano ID/handle in arene (`slotmap`) e contesti
  espliciti.
- Un runtime async nel core del testo.
- Un plugin host che gira nello stesso processo con accesso al core.
- Una "modalità paginata": con una struttura dati decente non serve.

---

## 6. Il ponte Fase 0, in concreto

```rust
// crates/oxi-latex-py/src/lib.rs
use pyo3::prelude::*;

#[pyfunction]
fn style(
    py: Python<'_>,
    text: &[u8],
    safe: usize,
    end: usize,
    mode: &str,
    envs: Vec<String>,
) -> PyResult<Py<PyBytes>> {
    // Nessun lavoro Python con il GIL tenuto: il loop Qt può girare.
    let styles = py.allow_threads(|| oxi_latex::style(text, safe, end, mode, &envs));
    Ok(PyBytes::new(py, &styles).unbind())
}

#[pymodule]
fn oxi_latex_py(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(style, m)?)?;
    Ok(())
}
```

Il modulo Python corrispondente fa solo:

```python
try:
    from . import oxi_latex_py as _native
except ImportError:          # nessun compilatore / piattaforma non supportata
    _native = None
```

Da qui in poi il codice Python non sa e non deve sapere quale implementazione
sta usando.
