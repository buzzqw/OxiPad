# Dismissione del ponte Python

> Stato: **il desktop OxiPad non usa Python**. Il codice Python resta nel repo
> solo come oracolo della 2.3.0 e come fallback dei test dei kernel, non come
> parte del prodotto.

## Cosa usa ancora Python

| Superficie | Uso | Stato |
|---|---|---|
| `crates/oxi-desktop` | binario `oxipad` | **zero Python** |
| `crates/oxi-*` (kernel) | test Rust e differential | zero Python a runtime |
| `crates/*-py` | build opt-in per l'oracolo Python | **fuori dalla build predefinita** |
| `core/pq_*_native` | moduli PyO3 per il fallback/oracolo | ponte temporaneo |
| `core/`, `editor/`, `ui/`, `plugins/`, `main.py` | applicazione 2.3.0 e test-oracolo | da rimuovere a parità chiusa |

## Condizioni per eliminare il ponte

1. Tutte le voci del ledger in stato `done` o `cut`; nessun `port` residuo.
2. Parità funzionale desktop verificata (pannelli, plugin, formati, sessioni).
3. I plugin della 2.3.0 hanno un equivalente Rust o un taglio approvato.
4. I test differenziali sono migrati a fixture Rust (corpus congelati), non
   eseguiti contro il Python.
5. `crates/*-py` non più necessari: rimozione dei crate PyO3. Oggi sono già
   fuori da `default-members`: una `cargo build`/`cargo test` normale non li
   compila.
6. **Fatto (2026-12-10)**: rimossi `pyproject.toml`, `setup.py`, `MANIFEST.in`,
   wheel, AppImage/deb/Flatpak, installer Windows, workflow di release Python e
   `tools/build_wheel.py`. L'oracolo usa `pytest.ini` e
   `tools/install_native.sh`.

## Ordine di lavoro

1. Portare i plugin restanti dietro l'interfaccia `oxi_plugin`.
2. Portare Find in Files e i pannelli mancanti (spreadsheet, PDF, Git, ...).
3. Congelare i corpus dei test Python in `fixtures/` e riscrivere i test in
   Rust.
4. Rimuovere i crate `*-py`, i moduli `core/pq_*_native` e il fallback.
5. Eliminare l'albero Python; conservare la 2.3.0 solo in un tag storico.

## Regola

Nessuna nuova funzione si scrive in Python. Ogni funzione nuova nasce in Rust,
dentro un crate `oxi-*`, con test Rust. Il ponte Python non cresce.
