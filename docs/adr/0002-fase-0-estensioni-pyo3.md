# 0002 — Fase 0: kernel nativi Rust dietro l'API Python esistente

- **Stato**: accettato
- **Data**: 2026-12-09
- **Decisori**: maintainer
- **Requisiti toccati**: `P2`, `P4`, `P5`, `P6`, `P7`, `S1`, `S2`, `C1`, `D1`

## Contesto

Il percorso v1 prevede un solo punto di consegna di valore: l'alpha al mese 9.
Prima di allora non c'è nulla di usabile in più rispetto alla 2.3.0, e se il
porting si ferma non resta niente.

Però il repo **ha già** il pattern che serve: `core._latex_native` e
`core._code_native` sono moduli di estensione opzionali compilati da `setup.py`
(storico; dal 2026-12-10 il packaging Python è rimosso e i moduli dell'oracolo
si installano con `tools/install_native.sh`),
importati con `try/except`, con fallback Python e con test che confrontano le due
implementazioni. Il lexer LaTeX passa da 625 ms a 47,5 ms.

## Opzioni

| Opzione | Pro | Contro |
|---|---|---|
| A. Riscrittura totale, niente prima del mese 9 | purezza architetturale | nessun valore per 9 mesi; nessuna via d'uscita |
| B. Ottimizzare il Python | nessun nuovo linguaggio | non risolve i loop caldi; il GIL resta |
| C. Kernel Rust dietro le firme Python esistenti | valore in 3–4 mesi, rischio quasi nullo, il lavoro confluisce nel core futuro | due linguaggi nel repo per un periodo; serve toolchain Rust in build |

## Decisione

C. Si crea un workspace di crate Rust con binding PyO3 (`maturin`), che
implementano **le stesse firme** delle funzioni Python calde. L'applicazione
resta Python/PyQt6. Primo kernel: il lexer LaTeX (l'oracolo
`tests/test_latex_native.py` esiste già), poi regex/search, parser/structure/
index LaTeX, BibTeX, diagnostiche, encoding.

Regole:

1. La firma Python non cambia: i test esistenti sono l'oracolo, non si riscrive
   l'harness.
2. Il fallback Python resta e resta testato.
3. Gli acceleratori C++ esistenti sono **congelati**: non si riscrivono e non si
   estendono.
4. Ogni kernel rilasciato deve dichiarare nel ledger quali requisiti migliora e
   di quanto.

## Conseguenze

- In 3–4 mesi la 2.x smette di scattare su editing, checker e ricerca.
- **Non** migliorano avvio, RAM, dimensione del binario, CPU a riposo, TUI/WASM:
  quelli richiedono la riscrittura (vedi `requisiti.md` §11).
- I kernel scritti ora sono i crate `pq-*` del core futuro: quando arriva il
  frontend nativo si rimuove il binding, non il codice.
- Il repo ospita due toolchain (setuptools per il C++ congelato, maturin per il
  Rust): accettato, sono moduli Python separati e non hanno FFI tra loro.

## Verifica

- Tutti gli 850 test della 2.3.0 verdi con i kernel Rust attivi.
- `P5` misurato: highlight LaTeX 3 MB sotto i 15 ms a freddo.
- Wheel costruita per Linux, Windows e macOS; installazione senza compilatore
  locale.

## Come si annulla

Si rimuove il modulo di estensione dall'elenco: il `try/except` già presente fa
tornare l'app al Python. Costo: minuti.
