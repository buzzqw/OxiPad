# Progetto MIRAGGIO

### Il piano strategico, v2

> *"Un editor. Ogni linguaggio. Ogni flusso di lavoro."* Stessa promessa, ma
> con una differenza rispetto al piano v1: prima i requisiti, poi il percorso,
> e il linguaggio come conseguenza.

Il piano v1 è in [`docs/storico/miraggio-v1.md`](docs/storico/miraggio-v1.md) e
resta una lettura utile per i dettagli tecnici. Questo documento lo sostituisce
nelle decisioni.

---

## 0. Sintesi

| Decisione | Scelta |
|---|---|
| **Requisiti** | quattro obiettivi tradotti in numeri e verifiche: [`docs/requisiti.md`](docs/requisiti.md) |
| **Percorso** | due tempi: kernel nativi dietro il Python (Fase 0), poi core senza UI: [`docs/percorso.md`](docs/percorso.md) |
| **Linguaggio** | Rust, come conseguenza dei requisiti, non come premessa |
| **Frontend** | TUI prima, desktop dopo: [`docs/adr/0003`](docs/adr/0003-tui-prima-del-desktop.md) |
| **Licenza** | Apache-2.0, una sola per tutto: [`docs/adr/0005`](docs/adr/0005-licenza-apache-2.0.md) |
| **Completezza** | ledger verificabile in CI, tagli approvati esplicitamente |
| **Orizzonte** | valore in 4 mesi (Fase 0), 3.0 a 30 mesi, con vie d'uscita in ogni fase |

---

## 1. Cosa cambia rispetto al piano v1

Quattro correzioni, in ordine di importanza.

**1. I requisiti vengono prima del linguaggio.** Il v1 sceglie Rust al §2 e
definisce i requisiti al §8, con "sicura" e "completa" lasciate a parole. Qui il
linguaggio non è una premessa: è una scelta registrata, con un costo di cambio
di due settimane.

**2. Esiste un percorso intermedio.** Il v1 ha un solo punto di consegna di
valore: l'alpha al mese 9. Qui la Fase 0 porta la 2.x a non scattare in 3–4
mesi, usando il pattern che il repo già usa (acceleratori nativi dietro le
firme Python) e scrivendolo in Rust. I kernel di oggi sono i crate del core di
domani: zero lavoro buttato, e una via d'uscita se il progetto si ferma.

**3. La TUI arriva prima del desktop.** Il toolkit desktop è la decisione
irreversibile più costosa e la più rischiosa. La TUI costa poco, mette alla prova
il contratto view-model e dà dogfooding in mesi, non anni.

**4. La completezza è un processo, non una percentuale.** "Feature Ledger al
100%" è una tautologia finché non si dice chi lo compila e come si verifica. Qui
il ledger ha uno schema, una validazione in CI, e i tagli sono decisioni
esplicite.

---

## 2. Il punto di partenza (verificato)

| Voce | Valore |
|---|---|
| Python | 117.890 righe, 246 file |
| Test | 850 raccolti |
| Plugin | 16 reali |
| Lingue | 6 (en 2064 chiavi, le altre ~1867) |
| Acceleratori nativi | `core._latex_native`, `core._code_native` (C++, opzionali, con fallback) |
| Dipendenze critiche da sostituire | PyQt6, QScintilla, QtWebEngine, Pygments, chardet, PyMuPDF, paramiko, psycopg2, keyring… |
| Licenza | Apache-2.0 (le release 2.x pubblicate restano EUPL-1.2 per chi le ha scaricate) |

**Colli di bottiglia strutturali** (da risolvere, non da riprodurre): QtWebEngine
(150–300 MB di RAM), GIL e interprete Python, la "modalità paginata" per file
enormi, la distribuzione PyInstaller (150–400 MB).

---

## 3. I quattro requisiti, e cosa implicano

**Veloce** → latenza tasto-pixel p99 < 16 ms, highlight LaTeX 3 MB < 15 ms,
indice di progetto < 5 ms. Raggiungibile con kernel nativi.

**Sicura** → quattro significati distinti: nessun exploit di memoria da input
ostile, nessuna esecuzione di codice all'apertura, plugin in sandbox, nessuna
perdita di dati. Tre su quattro sono indipendenti dal linguaggio; la prima è
l'argomento vero per un linguaggio memory-safe.

**Leggera** → < 35 MB a riposo, < 15 MB di binario base, CPU 0% da inattiva.
**Non** raggiungibile dentro Python + Qt: richiede la riscrittura.

**Completa** → ledger verificabile + tagli approvati. Non significa "tutte le
funzioni del manuale": significa "nessuna funzione persa in silenzio".

Dettaglio e condizioni di misura: [`docs/requisiti.md`](docs/requisiti.md).

---

## 4. Perché Rust (come conseguenza)

Il linguaggio è una variabile dipendente. Applicando i requisiti:

| Requisito | Cosa esclude | Cosa resta |
|---|---|---|
| "completa" | niente ecosistema di editor | Rust, C++, (Go) |
| "leggera" | runtime gestiti e GC | Rust, C++ |
| "sicura" | C++ non verificato, con un autore AI | Rust |
| "veloce" | niente | Rust, C++ |
| "portabile" (TUI, WASM, ARM) | Qt, C++ su WASM con effort alto | Rust |

Resta Rust. Non per gusto: perché è l'unico che soddisfa tutte e cinque **con
l'ecosistema già scritto** (tree-sitter, rope, regex lineare, `wasmtime`,
`wgpu`, `alacritty_terminal`, RustCrypto, `gix`).

E soprattutto: se il core di domani è Rust, ogni kernel scritto in C++ oggi è
lavoro da rifare domani. La coerenza col bersaglio vale più di uno 0% di
differenza di performance, che è quello che c'è tra Rust e C++ su questo codice.

---

## 5. L'architettura in due tempi

**Fase 0 (mesi 0–4)** — ibrida: PyQt6 resta la UI, i kernel lenti diventano
moduli di estensione Rust con le stesse firme Python. Il C++ esistente è
congelato. Obiettivo: editing, checker e ricerca istantanei.

**3.0 (mesi 4–30)** — core senza UI, frontend TUI poi desktop, contratto
comandi/snapshot/eventi. Gli stessi crate della Fase 0 perdono il binding e
guadagnano un frontend.

Diagramma e mappa dei crate: [`docs/architettura.md`](docs/architettura.md).

---

## 6. Il percorso

| Fase | Mesi | Cosa consegna | Gate |
|---|---|---|---|
| 0 | 0–4 | kernel nativi, la 2.x smette di scattare | G0: 850 test verdi, P5 < 15 ms, wheel su 3 OS |
| 1 | 2–12 | core Rust (`oxi-text`, `oxi-latex`, …) | G1: file da 1 GB, proptest, fuzz |
| 2 | 9–15 | TUI | G2: usabile per scrivere LaTeX e codice |
| 3 | 12–24 | desktop | G3: P1/P2/P8/P9, parità di flusso |
| 4 | 20–30 | parità, tagli, 3.0 | 100% del ledger |

Ogni fase ha una via d'uscita: se il progetto si ferma, l'utente ha comunque
qualcosa di meglio di prima. Dettagli: [`docs/percorso.md`](docs/percorso.md).

---

## 7. Cosa non faremo (e cosa non è un requisito)

- **Parità al 100% della 2.x come dogma.** I tagli candidati sono in
  `requisiti.md` §10: DB Oracle, motore di formule, WYSIWYG/DOCX, REST client,
  cronologia appunti, DAP. Da approvare, non decisi.
- Fedeltà pixel-perfect alla UI della 2.x: conta il flusso, non la posizione dei
  pulsanti.
- Un plugin host nello stesso processo con accesso al core.
- Una WebView obbligatoria.
- Una "modalità paginata".

---

## 8. Rischi e contromisure

| Rischio | Prob. | Impatto | Contromisura |
|---|---|---|---|
| Il progetto è più grande delle risorse | Alta | Alto | Fase 0 con valore immediato; vie d'uscita; tagli |
| Il toolkit desktop non regge | Media | Alto | cancello al mese 2 con criteri numerici; TUI già funzionante |
| Parità LaTeX sottostimata | Alta | Alto | differenziale su corpus reale; `oxi-latex` prima della UI |
| Regex Python non replicabile | Alta | Medio | livello di traduzione, `divergenze.md`, avviso esplicito all'utente |
| Struttura dati del buffer sbagliata | Media | Alto | byte UTF-8 tipizzati, `proptest`, decisione registrata (D-03) |
| Formati utente rotti | Media | Alto | bidirezionalità durante la sovrapposizione (ADR-0004) |
| Licenze incompatibili | Bassa | Alto | Apache-2.0 + allowlist `cargo-deny`; niente GPL statica |
| Il ledger diventa teatro | Alta | Medio | schema + validazione CI: nessuna voce senza test |

---

## 9. Metriche di successo per la 3.0

- [ ] 100% delle voci del ledger chiuse, o tagliate con decisione registrata.
- [ ] Tutte le soglie `P` rispettate su `REF-NOW` in CI (Linux, Windows, macOS).
- [ ] Zero divergenze non documentate nell'harness differenziale.
- [ ] 72 ore di fuzz senza crash.
- [ ] WCAG 2.2 AA e screen reader.
- [ ] Migrazione riuscita su 100 profili 2.x reali, con round-trip.
- [ ] Binario base < 15 MB, avvio < 80 ms su `REF-OLD`.

---

## 10. I primi 30 giorni

1. Approvare `docs/requisiti.md` e chiudere le decisioni irreversibili
   (`docs/decisioni.md`).
2. Aprire il workspace `crates/`, `rust-toolchain.toml`, `cargo-deny`, CI su
   Linux/Windows/macOS.
3. `maturin` nella 2.3.0 e primo kernel: porting del lexer LaTeX con l'oracolo
   `tests/test_latex_native.py`; misurare contro i 47,5 ms del C++.
4. Prototipo di `oxi-text` con benchmark su file da 1 GB.
5. Avviare il cancello del toolkit desktop in parallelo.
6. Scrivere ADR per le decisioni D-01…D-05.

---

*MIRAGGIO: perché da lontano sembrava impossibile, e da vicino è solo un
percorso con delle uscite.*
