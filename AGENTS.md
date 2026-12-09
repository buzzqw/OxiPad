# AGENTS.md

Istruzioni brevi per agenti (e per chi riprende il progetto dopo una pausa).
Il documento completo è [`miraggio-ai.md`](miraggio-ai.md); qui solo l'essenziale.

## Cos'è questo repository

Il codice **NotePadPQ 2.3.0** (Python/PyQt6, 117.890 righe, 850 test) è la
**specifica eseguibile** e l'**oracolo**. La nuova implementazione è
**MIRAGGIO**, e inizia dai kernel nativi dietro le firme Python esistenti.

## Ordine di lettura

1. [`docs/stato.md`](docs/stato.md) — dove siamo, cosa è bloccato
2. [`docs/requisiti.md`](docs/requisiti.md) — cosa significa "fatto"
3. [`docs/decisioni.md`](docs/decisioni.md) — cosa non si può decidere da soli
4. [`docs/percorso.md`](docs/percorso.md) — fasi e gate
5. [`miraggio-ai.md`](miraggio-ai.md) — il metodo completo

## Regole in cinque righe

1. Non inventare comportamenti: il Python e i suoi test sono la verità.
2. Non riscrivere codice che funziona (il C++ in `native/` è congelato).
3. Una funzione alla volta, con un test differenziale contro la 2.3.0.
4. Non prendere decisioni irreversibili (formati, API plugin, buffer, toolkit).
5. Non dire "fatto" senza test verdi e numeri misurati.

## Note del maintainer (2026-12-09)

1. **Test e benchmark solo quando servono.** Si eseguono i test mirati
   all'unità in corso; la suite completa e le misure di performance non sono
   un rituale.
2. **La parità non è un dogma.** Dove il kernel può fare meglio (semantica più
   corretta, meno casi limite, prestazioni) si adotta il comportamento
   migliore, purché il contratto visibile all'utente non peggiori. Ogni
   scostamento va registrato in `docs/divergenze.md`.
3. **Il bersaglio è Rust puro.** Ogni kernel vive in un crate Rust autonomo,
   senza dipendenze da PyO3; il binding e il fallback Python sono impalcatura
   temporanea della Fase 0, destinata a sparire.

## Comandi

```bash
# Oracolo
python -m pytest -q
QT_QPA_PLATFORM=offscreen python -m pytest tests/

# Ledger
python tools/ledger_check.py

# Fase 0 (quando esiste)
maturin develop --release
maturin build --release
```

## Licenza

Apache-2.0 per tutto il repository. Vedi [`LICENSE`](LICENSE) e [`NOTICE`](NOTICE).
