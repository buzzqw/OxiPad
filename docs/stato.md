# Stato del progetto

> Aggiornato: **2026-12-09**. Questo file è la memoria tra una sessione e l'altra.
> All'inizio di ogni sessione si legge; alla fine si aggiorna.

---

## Cosa esiste

| Artefatto | Stato |
|---|---|
| Codice 2.3.0 (oracolo) | copiato integralmente, non modificato |
| Requisiti | [`requisiti.md`](requisiti.md) — bozza da approvare |
| Decisioni | [`decisioni.md`](decisioni.md) — cinque irreversibili ancora aperte |
| Percorso | [`percorso.md`](percorso.md) — fasi e gate |
| Architettura | [`architettura.md`](architettura.md) — crate e regole |
| Verifica | [`verifica.md`](verifica.md) — oracolo, CI, definition of done |
| Ledger | [`ledger.toml`](ledger.toml) — 16 voci seed, validatore attivo |
| Divergenze | [`divergenze.md`](divergenze.md) — policy + 8 divergenze previste |
| ADR | 5 (0001–0005) |
| Codice nuovo | **nessuno** |

Verifica del ledger:

```bash
python tools/ledger_check.py    # 16 voci, 0 errori
```

---

## Cosa è in corso

Niente: la fase di documentazione è conclusa, il codice non è iniziato.

## Prossimi passi (in ordine)

1. **Approvare i requisiti** e le decisioni irreversibili D-01…D-05.
2. **Decidere i tagli** candidati (`requisiti.md` §10): è la leva che riduce più
   di ogni altra il rischio del progetto.
3. **Avviare la Fase 0**: workspace `crates/`, `maturin`, primo kernel (lexer
   LaTeX) con l'oracolo esistente.

---

## Domande aperte per il maintainer

| # | Domanda | Opzioni | Raccomandazione |
|---|---|---|---|
| 1 | Quali tagli approvi? | vedi `requisiti.md` §10 | rinviare Oracle, formule, WYSIWYG, REST client, appunti, DAP |
| 2 | I plugin Python 2.x vanno supportati (D3) o è un taglio? | supporto via JSON-RPC / taglio | supporto minimo via JSON-RPC |
| 3 | Il toolkit desktop: GPUI o alternativa? | cancello al mese 2 | decidere **solo** con i criteri del gate |
| 4 | "Avvio < 80 ms": cache calda o fredda? | proposta: calda p50 80 ms, fredda p95 400 ms | accettare la distinzione (`P1`/`P1b`) |
| 5 | Le lingue diverse dall'inglese sono a ~200 chiavi indietro: la parità include completarle? | sì / no | sì, ma dopo la parità funzionale |

---

## Blocchi

Nessun blocco tecnico. Il progetto è bloccato solo dalle decisioni in attesa
sopra: fino ad allora si può lavorare sui kernel della Fase 0, che non dipendono
da nessuna di esse.

### Anomalia rilevata nel punto di partenza

`tests/test_latex_native.py::test_native_scanner_matches_python_reference`
**fallisce già nella 2.3.0**, non per effetto della copia: l'acceleratore C++
compilato (`core/_latex_native*.so`) non è allineato alla reference Python.
È il primo esempio concreto del tipo di drift che il ledger e il differenziale
devono intercettare: non va corretto in silenzio, va registrato e deciso
(`divergenze.md`, classe C). Con il compilatore assente il test viene saltato,
quindi il problema è invisibile a chi usa il fallback Python.

Per riprodurre:

```bash
QT_QPA_PLATFORM=offscreen python -m pytest -q tests/test_latex_native.py
```

---

## Registro delle sessioni

| Data | Cosa è stato fatto |
|---|---|
| 2026-12-09 | Creata la cartella, copiato il sorgente 2.3.0, scritti documenti v2, ADR, ledger e validatore; licenza consolidata su Apache-2.0 |
