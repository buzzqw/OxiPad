# Percorso

> Principio: **ogni fase deve consegnare qualcosa di usabile, e nessuna fase deve
> essere un punto unico di fallimento.** Se il progetto si ferma, l'utente deve
> comunque avere in mano qualcosa di meglio di quello che aveva prima.

---

## 1. Realtà delle risorse

Il piano v1 ipotizza 22 persone a regime. L'ipotesi reale con cui è scritto
questo documento è: **un maintainer + agenti AI**, con la possibilità di
aggiungere persone a macchia. Le fasi non cambiano ordine se il team cresce:
cambia solo la loro durata.

Conseguenza diretta: il percorso è ottimizzato per **ridurre il tempo fino al
primo valore** e per **avere vie d'uscita**. Non per massimizzare l'eleganza.

---

## 2. Fase 0 — Kernel nativi dietro il Python (mesi 0–4)

**Obiettivo**: la 2.x smette di scattare dove fa male ogni giorno.

Si aggiungono moduli di estensione Rust (PyO3 + `maturin`) che implementano le
**stesse firme** delle funzioni Python calde. L'applicazione resta Python/PyQt6.
Gli acceleratori C++ esistenti (`_latex_native`, `_code_native`) sono
**congelati**: non si riscrivono.

| Ordine | Kernel | Oracolo già esistente | Requisito migliorato |
|---|---|---|---|
| 1 | Lexer LaTeX | `tests/test_latex_native.py` | P5 |
| 2 | Regex + ricerca (sintassi Python `re`) | `tests/test_latex_parser.py`, §18 manuale | P7, S1 |
| 3 | Parser / structure / index LaTeX | suite `test_latex_*` | P6, P5 |
| 4 | Checks + quickfixes | `test_latex_checks.py`, `test_latex_quickfixes.py` | P6 |
| 5 | Diagnostiche (log build) | `test_diagnostics.py` | P6 |
| 6 | BibTeX | `test_bibtex_*.py` | P6 |
| 7 | Encoding / EOL | `test_latex_encoding.py` | S1, C5 |
| 8 | Offset byte/char/UTF-16, multicursore | `test_non_latex_*.py` | P4 |

**Criteri di uscita (gate `G0`)**:

- [x] Tutti i test verdi con i kernel Rust attivi e con il fallback Python (`PQ_DISABLE_NATIVE=1`; CI Linux).
- [x] P5 misurato e sotto i 15 ms su `OBSSv2.tex` (10,8 ms).
- [x] P2 p99 < 16 ms digitando in un file LaTeX da 1 MB (proxy: 9,42 ms).
- [x] Wheel Linux installabile senza compilatore locale (Windows/macOS rinviati su indicazione del maintainer).
- [x] Nessuna regressione > 5% su nessuna metrica (`tools/bench/regression.py --check` in CI).

**Cosa la Fase 0 NON risolve**: avvio (P1/P1b), RAM (P8), CPU a riposo (P9),
dimensione del binario (P10), TUI e WASM (T5/T6). Per quelli serve la
riscrittura, e va detto all'utente senza giri di parole.

---

## 3. Fase 1 — Core Rust, con la 2.x come oracolo (mesi 2–12, in parallelo)

Si estraggono dai kernel della Fase 0 i crate veri, indipendenti dal binding
Python:

1. `oxi-text` (rope, undo, multi-selezione, offset tipizzati) — **per primo**:
   tutto il resto ci si appoggia.
2. `oxi-encoding`, `oxi-regex`.
3. `oxi-latex` (tokenizer → parser → structure → labels/refs/citations → index →
   checks → quickfixes), `oxi-bibtex`, `oxi-cwl`.
4. `oxi-config` (importatore QSettings), `oxi-session`, `oxi-build`.
5. `oxi-ui-model`: **il contratto** comandi → snapshot → eventi.

La 2.3.0 resta l'oracolo: ogni crate porta i test Python corrispondenti e un
test differenziale sul corpus (`docs/verifica.md`).

**Gate `G1`**: il core apre, modifica e salva un file da 1 GB rispettando P3;
`oxi-text` passa `proptest` e il fuzz; nessun crate fa lavoro bloccante sul
thread chiamante.

---

## 4. Fase 2 — TUI (mesi 9–15)

`oxi-tui` su `ratatui`. È il primo frontend perché costa poco e mette alla prova
il contratto view-model (ADR-0003).

**Gate `G2`**: la TUI è usabile per scrivere LaTeX e codice, gira in CI senza
display, e almeno il 30% delle voci di ledger è raggiungibile da terminale.

Nel frattempo, in parallelo: **cancello del toolkit desktop** (mese 2, decisione D-04):
120 Hz su file da 1 GB, IME CJK, `accesskit`, un componente compilato per WASM,
build MSVC/macOS senza patch.

---

## 5. Fase 3 — Desktop (mesi 12–24)

`oxi-desktop` su `oxi-ui` (fork controllato di GPUI o alternativa scelta dal
cancello). Accessibilità e IME dal primo componente (`A1`–`A4`), non alla fine.

**Gate `G3`**: P1, P2, P8, P9 rispettati su desktop; parità di flusso di lavoro
con la 2.x per i casi d'uso del manuale; migrazione automatica dei profili utente.

---

## 6. Fase 4 — Parità, tagli e rilascio (mesi 20–30)

- Chiusura del ledger: ogni voce `done` ha un test che esiste e passa.
- Tagli approvati: ogni funzione non portata ha una decisione registrata.
- Audit di accessibilità, fuzz prolungato, audit di sicurezza esterno.
- Packaging, migrazione con un clic, manuali, `3.0`.

---

## 7. Punti di uscita (exit ramps)

Il percorso è progettato per non avere un dirupo.

| Scenario | Cosa succede | Cosa resta all'utente |
|---|---|---|
| Tutto procede | 3.0 completa | Il prodotto migliore |
| Il progetto si ferma dopo la Fase 0 | niente core Rust | 2.x veloce su editing, checker e ricerca |
| Si ferma dopo la Fase 1 | niente UI | I crate del core restano usabili da Python e da tool esterni; la 2.x resta |
| Il toolkit desktop fallisce il cancello | si cambia base, o si resta su TUI | La TUI è già un editor usabile |
| I tagli non bastano | si allunga la Fase 4 | La parità parziale è dichiarata, non nascosta |

Regola: **nessuna fase può rendere inutilizzabile ciò che la fase precedente ha
consegnato**.

---

## 8. Ordine non negoziabile

1. Requisiti prima del linguaggio (ADR-0001).
2. Buffer prima della UI (non si riscrive la UI tre volte).
3. Formati utente prima della migrazione (ADR-0004).
4. Sicurezza prima dei plugin di terzi.
5. TUI prima del desktop (ADR-0003).
6. Nessuna funzione nuova prima della parità, tranne quelle approvate.

---

## 9. Timeline

```
Mese:     0    4    8    12   16   20   24   30
Fase 0   ████
Fase 1     ███████████████
Fase 2            ██████████
Fase 3                  ██████████████
Fase 4                            ██████████
Gate           G0   G1    G2   G3             3.0
                ▲    ▲     ▲    ▲
```
