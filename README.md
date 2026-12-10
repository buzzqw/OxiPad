# OxiPad — editor LaTeX in Rust

OxiPad è l'editor della versione 3: il desktop, i kernel e i plugin sono **Rust**.
La cartella contiene ancora lo snapshot completo di NotePadPQ 2.3.0, che resta la
**specifica eseguibile** e l'**oracolo dei test**, non il prodotto.

## Runtime: solo Rust

- Il binario `oxipad` (`crates/oxi-desktop`) non usa Python: buffer, editor,
  sintassi, encoding, ricerca, build, PDF, plugin e UI sono Rust.
- I moduli Python `core/pq_*_native` e i crate `*-py` sono **solo un ponte di
  test** per il fallback e l'oracolo; il desktop non li collega.
- `Pygments` è una libreria Python, ma **non gira in OxiPad**: `oxi-syntax` è un
  interprete Rust delle grammatiche; le tabelle in `fixtures/syntax/lexers.json`
  sono state esportate una tantum e sono input di build, non un runtime Python.
- TextMate non è usato: sarebbe un secondo motore di sintassi e non serve alla
  parità 2.3.0. Resta un'estensione futura per grammatiche VS Code.
- Il piano per eliminare del tutto il ponte `*-py` e il packaging Python è in
  [`docs/migrazione-python.md`](docs/migrazione-python.md).
- Per riprendere da un altro computer: [`docs/handoff.md`](docs/handoff.md).

Verifica rapida:

```bash
cargo tree -p oxi-desktop --edges normal | grep pyo3 && echo "errore: Python nel desktop" || echo "desktop Rust puro"
```

## Regola numero zero

**Il codice Python in questa cartella è la specifica.** I manuali descrivono il
comportamento atteso, i test sono il contratto minimo. Quando codice, test e
manuali divergono, non si sceglie: si segnala al maintainer.

## Ordine di lettura

| # | Documento | A cosa serve |
|---|---|---|
| 0 | [`miraggio.md`](miraggio.md) | Il piano strategico v2: requisiti, percorso, linguaggio come conseguenza |
| 1 | [`docs/requisiti.md`](docs/requisiti.md) | Le quattro parole (veloce, sicura, leggera, completa) trasformate in numeri, condizioni e verifiche |
| 2 | [`docs/decisioni.md`](docs/decisioni.md) | Cosa è reversibile e cosa no: dove va speso il budget di decisione |
| 3 | [`docs/percorso.md`](docs/percorso.md) | Le fasi, i cancelli, i punti di uscita. Valore consegnabile in ogni fase |
| 4 | [`docs/architettura.md`](docs/architettura.md) | Crate, confini, regola del C++ congelato, mappa requisito → componente |
| 5 | [`docs/verifica.md`](docs/verifica.md) | Oracolo, test differenziali, fuzz, benchmark, definition of done |
| 6 | [`docs/ledger.md`](docs/ledger.md) | Come si dimostra che "completa" è vera |
| 7 | [`docs/divergenze.md`](docs/divergenze.md) | Politica per tutto ciò che *non* può coincidere con il Python |
| 8 | [`miraggio-ai.md`](miraggio-ai.md) | **Il prompt operativo per l'agente**: leggilo per intero a ogni sessione |
| 9 | [`docs/stato.md`](docs/stato.md) | Dove siamo, cosa è bloccato, cosa serve dal maintainer |
| 10 | [`AGENTS.md`](AGENTS.md) | Riassunto in una pagina per agenti e per chi riprende dopo una pausa |

I documenti storici (piano precedente e prompt v1) sono in
[`docs/storico/`](docs/storico/), **non modificati**: servono come traccia delle
decisioni già prese e come fonte di dettagli tecnici validi (la mappa del codice,
le ricette di traduzione).

## Cosa c'è in questa cartella

```
NotePadPQv2/
├── miraggio.md           piano strategico v2
├── miraggio-ai.md        prompt operativo per l'agente (da leggere a ogni sessione)
├── AGENTS.md             riassunto breve + comandi
├── docs/                 documentazione operativa
│   ├── requisiti.md      soglie e condizioni di misura
│   ├── decisioni.md      reversibile / irreversibile, tagli approvati
│   ├── percorso.md       fasi, gate, vie d'uscita
│   ├── architettura.md   crate, confini, regole di costruzione
│   ├── verifica.md       oracolo, differenziali, CI, definition of done
│   ├── ledger.md         schema del ledger
│   ├── ledger.toml       stato di ogni funzione (16 voci seed)
│   ├── divergenze.md     registro delle differenze rispetto al Python
│   ├── stato.md          dove siamo e cosa è bloccato
│   ├── adr/              5 decisioni architetturali registrate
│   └── storico/          piano v1, prompt v1, README 2.3.0 — non modificati
├── tools/ledger_check.py validatore del ledger (python tools/ledger_check.py)
├── core/ editor/ ui/ ... sorgente 2.3.0 invariato (oracolo)
├── native/               acceleratori C++ 2.3.0 (congelati, vedi architettura)
├── tests/                test-oracolo 2.3.0 (pytest)
├── pytest.ini            configurazione dell'oracolo
└── tools/install_native.sh  moduli PyO3 per l'oracolo
```

## Numeri verificati del punto di partenza

Rilevati il 2026-12-09 su questa copia:

| Voce | Valore |
|---|---|
| Righe Python | 117.890 in 246 file `.py` |
| Test raccolti da pytest | **1767** (nativi) / **991** (fallback) |
| Plugin | **16** plugin reali in `plugins/` (più `base_plugin`, `plugin_manager` e `__init__`) |
| Lingue | 6: `en` 2064 chiavi, `it` 1862, `de/es/fr/pl` 1867 |
| Acceleratori nativi | `core._latex_native` e `core._code_native` (C++, opzionali, con fallback Python) |
| Python di riferimento | 3.14.10 (`requires-python >= 3.10`) |
| Licenza | Apache-2.0 (le release 2.x già pubblicate restano EUPL-1.2) |

## Come si esegue l'oracolo

```bash
python -m pytest -q                                  # tutti i test
QT_QPA_PLATFORM=offscreen python -m pytest tests/    # senza display
```

L'oracolo usa i moduli Rust compilati:

```bash
tools/install_native.sh          # build + copia in core/
PQ_DISABLE_NATIVE=1 python -m pytest -q tests/   # fallback Python puro
```

## Licenza

Tutto il repository — codice nuovo, codice 2.3.0, documentazione — è distribuito
sotto **Apache License 2.0** ([`LICENSE`](LICENSE), [`NOTICE`](NOTICE)).

È permissiva come la MIT, ma con tre cose che la MIT non ha: una concessione
esplicita sui brevetti, termini chiari per i contributi e la tutela del nome del
progetto (il fork è libero, il marchio no). È lo standard de facto per editor e
tool di sviluppo scritti in Rust: Neovim, Lapce, Alacritty.

I contributi richiedono `Signed-off-by` (vedi [`CONTRIBUTING.md`](CONTRIBUTING.md)).
