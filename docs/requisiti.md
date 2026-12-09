# Requisiti

> Un requisito è un **numero** o un **comportamento osservabile**, con una
> **condizione di misura**. "Veloce", "sicura", "leggera", "completa" non sono
> requisiti: sono etichette. Questo documento le traduce.
>
> Ogni requisito ha un ID stabile, una soglia, un metodo di verifica e uno stato.
> Se un requisito non è verificabile, va riscritto o eliminato.

Stato: **bozza da approvare** — 2026-12-09.

---

## 0. Come si legge

| Campo | Significato |
|---|---|
| ID | Identificatore stabile (`P1`, `S3`, `C2`…). Non si riusa mai. |
| Soglia | Il valore da rispettare. Se non c'è un numero, non è un requisito. |
| Misura | Come si ottiene quel numero (benchmark, test, scenario manuale) |
| Priorità | `MUST` = blocca il rilascio · `SHOULD` = deroga motivata · `NICE` = dopo la parità |
| Stato | `aperto` / `in verifica` / `soddisfatto` / `derogato` |

**Deroga**: un requisito si può non rispettare, ma solo con una decisione scritta
in `docs/decisioni.md` e approvata dal maintainer. Una deroga non documentata è
un bug.

---

## 1. Hardware di riferimento

Le soglie valgono su tre macchine, indicate con sigle stabili:

| Sigla | Macchina | Ruolo |
|---|---|---|
| `REF-OLD` | Portatile x86_64 di 5 anni, 4 core, 8 GB RAM, SSD SATA, GPU integrata | Deve *girare bene*: è il minimo commerciabile |
| `REF-NOW` | Desktop x86_64 di fascia media, 8 core, 32 GB RAM, NVMe, GPU discreta | Deve *volare*: è il target dei numeri |
| `REF-MAC` | Apple Silicon (M1 base) | Portabilità e rese grafiche |

Se una soglia non specifica la macchina, vale su `REF-NOW`. Ogni misura registra
macchina, sistema, versione del toolchain e profilo di build.

---

## 2. Prestazioni (`P`)

L'unità di misura del progetto è **la latenza percepita**, non il throughput.
Tutti i benchmark sono end-to-end o su funzioni pubbliche: mai su micro-funzioni
interne, mai con dati pre-caricati che nella realtà non esistono.

| ID | Requisito | Soglia | Misura |
|---|---|---|---|
| **P1** | Avvio fino al primo frame dipinto (page cache calda, caso normale di un'app già usata) | p50 < 80 ms · p95 < 150 ms | Cronometro nel binario dal `main()` al primo present; media di 30 avvii |
| **P1b** | Avvio a cache **fredda** (primo avvio dopo il boot) | p95 < 400 ms | Stesso punto di misura, cache svuotata prima di ogni avvio |
| **P2** | Latenza tasto → pixel, digitazione continua | p50 < 8 ms · p99 < 16 ms | Iniezione di 500 tasti su file LaTeX da 1 MB; timestamp nel gestore evento e nel present |
| **P3** | Apertura file da 1 GB fino all'editing reale (non "modalità paginata") | < 300 ms | File generato, misura fino a 100 edit andati a buon fine |
| **P4** | 10.000 cursori, una modifica che li tocca tutti | < 16 ms per modifica | Test sintetico; nessun frame perso in scorrimento |
| **P5** | Highlight LaTeX di 3 MB (`OBSSv2.tex`) | a freddo < 15 ms · incrementale per 1 carattere < 1 ms | Benchmark `criterion`; il riferimento 2.3.0 è 47,5 ms con C++ / 625 ms con Python |
| **P6** | Indice di progetto LaTeX, un file modificato su 4 | < 5 ms · a freddo < 30 ms | Misura sul progetto multi-file del corpus |
| **P7** | Ricerca in un repository da 100.000 file | letterale < 1 s · regex < 5 s | `REF-NOW`, disco NVMe, corpus sintetico; parallela |
| **P8** | RAM a vuoto (1 tab vuota, nessun LSP) | < 35 MB RSS | `smaps_rollup` dopo 60 s di inattività |
| **P8b** | RAM con 50 tab + anteprima Markdown | < 150 MB RSS, LSP esclusi | Stesso metodo |
| **P8c** | RAM con file da 1 GB aperto | < 150 MB **privati** (le pagine file-backed non contano) | USS/private dirty; l'mmap non deve contare come heap |
| **P9** | CPU a riposo, finestra in primo piano e in background | < 0,1% su 60 s · 0 wakeup di timer | `pidstat`/`powertop`; i wakeup del watcher filesystem si contano e si giustificano |
| **P10** | Dimensione binario | base < 15 MB · completo < 40 MB, senza componenti scaricabili | `strip`, release; grammatiche, pdfium e dizionari sono esclusi dal conteggio e scaricati su richiesta |
| **P11** | Nessuna regressione | > 5% su una metrica `P` blocca il merge | Confronto automatico con la baseline in CI |

**Regola anti-inganno**: un benchmark che misura una funzione interna non
sostituisce mai una soglia `P`. Se `P2` non si può misurare, il renderer non è
pronto — non è il requisito a essere sbagliato.

---

## 3. Sicurezza (`S`)

"Sicura" qui ha quattro significati distinti, e ognuno ha la sua verifica.

### 3.1 Sicurezza della memoria e dell'input

| ID | Requisito | Soglia | Misura |
|---|---|---|---|
| **S1** | Aprire un file ostile non può corrompere la memoria del processo | 0 crash e 0 UB su 24 h di fuzz per ogni parser | `cargo-fuzz` su LaTeX, BibTeX, SyncTeX, encoding, buste cifrate, diagnostiche, plugin IPC |
| **S2** | Nessun `unsafe` nei crate che toccano input esterno | 0 blocchi, salvo `// SAFETY:` + test dedicato | `#![forbid(unsafe_code)]` nei crate parser; auditi a mano |
| **S3** | Aprire un documento non esegue codice | 0 esecuzioni | Test: file `.tex`, `.pdf`, `.docx`, `.ods` con payload attivi; il processo non deve lanciare shell, rete o `\write18` |
| **S4** | Un file malevolo non può far leggere/scrivere fuori dal workspace | 0 accessi | Test con symlink, `..`, percorsi UNC, file speciali (`/dev/zero`), zip-slip |

### 3.2 Sandbox e terze parti

| ID | Requisito | Soglia | Misura |
|---|---|---|---|
| **S5** | Un plugin dichiara i permessi (fs, rete, processi) e l'host li fa rispettare | 100% dei permessi non dichiarati rifiutati | Test negativi per ogni capacità, per plugin WASM e JSON-RPC |
| **S6** | I plugin Python 2.x non hanno accesso a `MainWindow` | 0 import di `ui.*` nei plugin | Test statico sull'API esposta |

### 3.3 Integrità e dati

| ID | Requisito | Soglia | Misura |
|---|---|---|---|
| **S7** | Salvataggio atomico: un crash a metà scrittura non perde né corrompe il file | 0 perdite su 1000 kill a offset casuali | Test con `SIGKILL` iniettato nel writer; poi rilettura e confronto |
| **S8** | Backup automatico prima di ogni migrazione di formato | sempre | Test di migrazione che verifica l'esistenza e la validità del backup |
| **S9** | Modifiche esterne mai sovrascritte in silenzio | sempre: conflitto esplicito | Test con secondo processo che scrive durante l'editing |
| **S10** | Formati cifrati compatibili byte per byte (`NPQ1:AGCM`, `NPQ1:C20P`, legacy pre-NPQ1) | decrypt di fixture 2.x = plaintext identico · encrypt = decryptabile dalla 2.x | Test incrociati con fixture generate da questa cartella |

### 3.4 Segreti e aggiornamenti

| ID | Requisito | Soglia | Misura |
|---|---|---|---|
| **S11** | Nessun segreto in chiaro su disco o nei log | 0 occorrenze | Test che cerca chiavi/token nei file scritti e nell'output di `tracing` |
| **S12** | Aggiornamenti e componenti scaricati sono firmati e verificati | 100% rifiutati se la firma non è valida | Test con firma manomessa (minisign) |

---

## 4. Completezza (`C`)

"Completa" è il requisito più costoso e il più facile da falsificare. Per questo
non è una percentuale: è un **processo**.

| ID | Requisito | Soglia | Misura |
|---|---|---|---|
| **C1** | Ogni funzione visibile all'utente ha una voce nel ledger con test di accettazione | 100% delle voci `done` hanno un test che esiste e passa | Script di validazione del ledger in CI (vedi `ledger.md`) |
| **C2** | Nessuna funzione viene rimossa senza decisione esplicita e registrata | 0 rimozioni non approvate | `docs/decisioni.md`, sezione "tagli approvati" |
| **C3** | Un bug noto della 2.3.0 o si replica o si corregge con divergenza documentata | 100% dei bug noti tracciati | `docs/divergenze.md` |
| **C4** | Nessuna stringa utente scritta a mano nel codice | 100% via i18n | Lint che cerca stringhe letterali nei widget |
| **C5** | Ogni impostazione della 2.3.0 ha un equivalente 3.0 (o un taglio approvato) | 100% | Importatore + test su un `.conf` di riferimento |

---

## 5. Compatibilità (`D`)

La 2.x resta in manutenzione mentre la 3.0 entra in uso: la convivenza è un
requisito, non un dettaglio.

| ID | Requisito | Soglia | Misura |
|---|---|---|---|
| **D1** | Import automatico di impostazioni, sessioni, profili di build, snippet, template, CWL | 100% dei campi con significato equivalente | Test su profili 2.3.0 reali; idempotente, con backup |
| **D2** | **Bidirezionalità** durante il periodo di sovrapposizione: un utente può tornare alla 2.x senza perdere impostazioni o sessione | round-trip 2.x → 3.0 → 2.x senza perdita | Test di round-trip; richiede che i formati originali restino la fonte di verità o che si scrivano entrambi |
| **D3** | I plugin Python di terze parti continuano a funzionare, o la rimozione è un taglio approvato | 100% dei plugin dichiarati supportati | Harness JSON-RPC con plugin reali |
| **D4** | I temi 2.x (`config/themes.py`) si importano senza perdita di colori | diff visivo 0 | Screenshot di riferimento per tema |

---

## 6. Portabilità (`T`)

| ID | Target | Requisito |
|---|---|---|
| **T1** | Linux x86_64 / aarch64 / riscv64, Wayland **e** X11 | Binario nativo; nessuna dipendenza di sistema obbligatoria |
| **T2** | Windows 10/11 x86_64 / ARM64 | Build MSI + portabile; nessuna finestra di console dai sottoprocessi |
| **T3** | macOS 12+ universal (Intel + Apple Silicon) | Firmato e notarizzato |
| **T4** | FreeBSD / OpenBSD | Build in CI dedicata; funzioni dipendenti da GPU degradano |
| **T5** | SSH, container, server senza grafica | Frontend TUI con le stesse funzioni di core |
| **T6** | Browser | Build WASM; file system via File System Access API o backend remoto |

`MUST`: T1, T2, T3, T5. `SHOULD`: T4, T6.

---

## 7. Accessibilità (`A`)

| ID | Requisito | Soglia | Misura |
|---|---|---|---|
| **A1** | Ogni widget personalizzato espone un nodo `accesskit` con ruolo, nome e stato | 100% dei componenti | Test automatici sull'albero + ispezione manuale |
| **A2** | WCAG 2.2 AA: contrasto, focus visibile, navigazione completa da tastiera | 0 violazioni | Audit + test di contrasto sul tema chiaro e scuro |
| **A3** | IME CJK, tasti morti e composizione emoji su tutte le piattaforme | 0 regressioni | Matrice manuale per release + test automatico dove possibile |
| **A4** | Screen reader: Orca, NVDA, VoiceOver | Flusso base completo | Prova manuale registrata per release |

---

## 8. Privacy (`V`)

| ID | Requisito | Soglia |
|---|---|---|
| **V1** | Nessuna telemetria attiva per default | 0 connessioni non richieste — verificato con il firewall in CI |
| **V2** | Le funzioni AI/cloud sono opt-in, disattivate per default, e dichiarano cosa inviano | 0 invii senza consenso esplicito |
| **V3** | Nessun dato utente lascia la macchina durante import, migrazione o aggiornamento | 0 |

---

## 9. Non requisiti dichiarati

Cose che **non** sono obiettivi, per evitare di inseguirle:

- Compatibilità binaria o ABI con la 2.x (solo i formati utente contano).
- Supporto a plugin Qt/PyQt6 nella 3.0.
- Fedeltà pixel-perfect della UI desktop alla 2.x: conta il flusso di lavoro, non la posizione dei pulsanti.
- Tempi di build del progetto sotto i 5 minuti su hardware vecchio: è una metrica del build, non dell'editor.
- Ogni funzione di ogni linguaggio: conta ciò che serve per lavorare, misurato sul corpus.

---

## 10. Tagli candidati (da approvare, non decisi)

Il piano v1 promette parità al 100% su 118.000 righe che coprono ~10 prodotti
diversi. Questa è la lista dei candidati al **rinvio o alla deprecazione**, con
la raccomandazione dell'agente. **Nessuna voce è decisa**: serve l'approvazione
del maintainer (§C2) e va registrata in `docs/decisioni.md`.

| Area | Costo stimato | Raccomandazione | Perché |
|---|---|---|---|
| DB Oracle (driver OCI) | alto | rinvia | utenza ristretta, driver nativo pesante, quasi sempre c'è un client esterno |
| Motore di formule spreadsheet | molto alto | rinvia (prima sola lettura) | è un prodotto a sé (IronCalc o Excel); la lettura copre l'80% dell'uso |
| Rich text WYSIWYG / DOCX | alto | rinvia | `pandoc` esterno copre il caso reale; l'editor nativo è mesi |
| FTP/SFTP | medio | porta | usato, ma senza UI dedicata: file system remoto nel workspace |
| Hex viewer | basso | porta | economico, spesso usato |
| Cronologia appunti | basso | rinvia | economico ma non distintivo |
| Websearch / AI / LanguageTool | medio | porta dopo la parità | dipendono da servizi esterni; opzionali e disattivati |
| REST client | medio | rinvia | prodotto a sé; c'è `httpie`/`bruno` |
| Compare / merge | medio | porta | integrato nel flusso git, difficile da sostituire |
| Vim mode | medio | porta dopo la parità | utenza fedele, ma non blocca l'MVP |
| DAP | medio | rinvia | era già "nuovo" nel piano v1: non è parità |

Criteri usati: frequenza d'uso dichiarata dai manuali/menu, unicità rispetto a
strumenti esterni, costo di manutenzione nel tempo, rischio di regressione.

---

## 11. La conseguenza più importante

Dividendo i requisiti per ciò che è raggiungibile **dentro** Python + Qt:

| Requisito | Raggiungibile in Python + Qt? |
|---|---|
| P2, P4, P5, P6, P7 (editing, checker, ricerca) | **sì**, con kernel nativi |
| P1, P1b, P8, P8b, P9, P10 (avvio, RAM, CPU, binario) | **no** (import Python, Qt6, QtWebEngine, PyInstaller) |
| S1, S2 (memoria sicura) | **parzialmente** (i kernel sì, il resto no) |
| T5, T6 (TUI, WASM) | **no** (Qt non ci va) |
| C, D (parità, compatibilità) | **sì**, indipendentemente dalla UI |

Questa tabella non nomina alcun linguaggio, ed è la ragione per cui il percorso
è diviso in due: ciò che si può ottenere subito e ciò che richiede la
riscrittura. Vedi `percorso.md`.
