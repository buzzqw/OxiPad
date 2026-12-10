# Decisioni: reversibile vs irreversibile

> Regola: **si decide con cura ciò che non si può annullare; il resto si decide
> in fretta e si cambia se sbaglia.**
>
> Il piano v1 spende venti pagine sulla scelta del linguaggio (reversibile) e una
> riga sui formati dei file utente (irreversibile). Questo documento ribalta il
> rapporto.

---

## 1. Tabella delle decisioni

| ID | Decisione | Reversibile? | Costo se si cambia | Entro quando | Stato |
|---|---|---|---|---|---|
| **D-01** | Formati utente: impostazioni, sessioni, profili, snippet, template | **No** | perdita dati utente | prima del primo rilascio con scrittura | **deciso: TOML versionato + import 2.x una tantum** (ADR-0008) |
| **D-02** | API dei plugin (permessi, compatibilità 2.x, ABI) | **No** | rottura dell'ecosistema | prima del primo plugin WASM | **deciso: Rust/WASM firmato, niente Python; ABI JSON v1 su wasmi** (ADR-0008, ADR-0012) |
| **D-03** | Modello del buffer (unità, rope, undo) | **Quasi no** | 30 crate costruiti sopra | prima di `oxi-text` | **deciso: piece table byte UTF-8, undo ad albero** (ADR-0009) |
| **D-04** | Toolkit UI desktop | **No** | 6–12 mesi-persona | mese 2 (cancello) | **deciso: iced 0.14** (ADR-0007) |
| **D-05** | Modello di sicurezza (dove gira il codice non fidato) | **No** | compromesso su tutti i target | prima dei plugin di terzi | **deciso: WASM firmato, capability, rete off** (ADR-0008) |
| **D-06** | Linguaggio dei kernel nativi | Sì | 2 settimane per 1.500 righe | — | **deciso: Rust** (ADR-0002) |
| **D-07** | Motore regex | Sì | giorni | — | default: `regex` + `fancy-regex` |
| **D-08** | Motore diff | Sì | giorni | — | default: `imara-diff` |
| **D-09** | Emulatore terminale | Sì | settimane | — | default: `alacritty_terminal` |
| **D-10** | Renderer PDF | Sì | settimane | — | default: `pdfium` + `hayro` |
| **D-11** | Libreria i18n | Sì | settimane | — | **rinviata**: prima a parità con il JSON attuale |
| **D-12** | Layout dei crate / monorepo | Sì | giorni | — | aperta |
| **D-13** | Ordine dei frontend | Sì | settimane | — | **deciso: TUI prima** (ADR-0003) |
| **D-14** | Licenza unica per tutto il repository | No, ma correggibile con il consenso dei contributori | cambio di licenza futuro | prima del primo contributo esterno | **deciso: Apache-2.0** (ADR-0005) |

---

## 2. Le cinque decisioni irreversibili

### D-01 — Formati utente

**Cosa comprende**: file di impostazioni, `session.json`, sessioni nominate,
profili di build (`latex_profiles`), snippet, template, `disabled_plugins.json`,
`trusted_plugins.json`, cronologia, dizionario personale.

**Il problema**: il piano v1 vuole passare a TOML "versionato con migrazioni".
Ma promette anche 12 mesi di manutenzione della 2.x. Se la 3.0 scrive solo TOML,
un utente che torna alla 2.x **perde tutto**. Questo viola il requisito **D2**.

**Opzioni**:

| Opzione | Pro | Contro |
|---|---|---|
| A. INI/QSettings resta la fonte di verità; TOML è vista derivata | bidirezionale per costruzione; zero rischio | due formati da mantenere |
| B. TOML come fonte di verità, esportazione verso INI alla chiusura | formato moderno | richiede scrittura fedele all'indietro; test difficili |
| C. Solo TOML, migrazione a senso unico | più semplice | rompe D2; inaccettabile durante la sovrapposizione |

**Raccomandazione**: **A** fino alla fine della manutenzione 2.x, poi si valuta B.
La decisione va presa **prima** che esista un salvataggio di impostazioni in 3.0,
non dopo.

**Verifica di accettazione**: test di round-trip `2.x → 3.0 → 2.x` su un profilo
reale, con diff vuoto su tutti i campi semanticamente equivalenti.

### D-02 — API dei plugin

**Cosa comprende**: cosa può fare un plugin, come lo dichiara, cosa vede del
documento, come si disegna un pannello, come si chiede un comando.

**Perché è irreversibile**: 16 plugin integrati + plugin di terze parti esistenti.
Un'API pubblica non si cambia con un `sed`.

**Metodo (non opinione)**: il censimento. Per ognuno dei 16 plugin di questa
cartella, elencare ogni accesso a `MainWindow`, editor, impostazioni, filesystem,
rete e processi. L'unione degli usi reali **è** la prima versione dell'API. Non
si progetta a tavolino: si misura.

**Da decidere prima dell'implementazione**:

1. I plugin integrati restano crate (sì, per velocità) ma usano la **stessa**
   interfaccia dei plugin di terzi, o un'interfaccia interna?
2. Il ponte JSON-RPC per i plugin Python 2.x è un requisito (D3) o un taglio?
3. Sandbox WASM: permessi granulari per file (singolo path) o per capability (fs)?
4. I pannelli plugin possono disegnare pixel propri o solo widget dichiarativi?
   La seconda è compatibile con TUI e WASM; la prima no.

**Verifica di accettazione**: un plugin di terze parti reale (es. uno della 2.x)
gira via JSON-RPC senza modifiche al suo codice.

### D-03 — Modello del buffer

**Cosa comprende**: unità degli offset, struttura dati, semantica dell'undo,
transazioni multi-cursore, gestione del file originale.

**Perché è "quasi" irreversibile**: tutto il core ci costruisce sopra. L'errore
classico è scegliere `usize` nudi e scoprire al mese 8 che serviva UTF-16 per
l'LSP.

**Decisioni minime da registrare**:

1. Unità interna: **byte UTF-8**, in newtype (`ByteOffset`, `CharOffset`,
   `Utf16Offset`, `Point { row, col_bytes }`). Mai `usize` nudi nelle API.
2. Struttura: rope con nodi 1–4 KB e metriche aggregate (byte, righe, UTF-16),
   o piece table sopra mmap per i file grandi.
3. Undo: albero con transazioni (non pila), una transazione per operazione
   multi-cursore, raggruppamento per tempo e tipo.
4. Modifiche esterne: revisione monotona + invalidazione; nessun risultato
   applicato a una revisione vecchia.

**Verifica di accettazione**: `proptest` — qualunque sequenza di edit/undo/redo
riporta il buffer allo stato atteso; round-trip di serializzazione identico.

### D-04 — Toolkit UI desktop

**Cosa comprende**: GPUI fork, Xilem, Floem, wgpu da zero.

**Perché è irreversibile**: 6–12 mesi-persona, e l'accessibilità non si aggiunge
alla fine.

**Il cancello (mese 2)**: non è una riunione, è un benchmark. Deve superare tutti
questi punti, altrimenti si cambia base:

1. Testo: file da 1 GB, scorrimento a 120 Hz, nessun frame > 16 ms.
2. IME CJK completo (composizione, candidati, commit) su Wayland e Windows.
3. Albero `accesskit` navigabile da screen reader.
4. Un componente compilato per `wasm32` (anche solo un pannello).
5. Build su Windows con MSVC e su macOS senza patch locali.

**Decisione (2026-12-09)**: **iced 0.14.0**, licenza MIT, Rust stabile. La TUI
non è più prerequisito; il desktop è il primo frontend. gpui-kit/GPUI è stato
scartato perché richiede `gpui-pre` (snapshot pre-rilascio) e `DropGuard`
instabile. Dettagli, benchmark e verifica: `docs/adr/0007-desktop-iced.md` e
`docs/bench/ui-frameworks.md`.

### D-05 — Modello di sicurezza

**Cosa comprende**: chi esegue il codice non fidato, con quali permessi, e come
si fa rispettare il confine.

**Decisioni minime**:

1. Input non fidato = qualunque file aperto (documento, archivio, PDF, file
   cifrato, log di build). Deve essere trattato come ostile.
2. Plugin di terzi: WASM con permessi dichiarati, oppure processo separato via
   JSON-RPC. Mai nello stesso processo con accesso al core.
3. Rete: solo su azione esplicita; nessun client HTTP implicito nei parser.
4. Aggiornamenti: firma obbligatoria, nessuna eccezione.

**Verifica di accettazione**: i test negativi di `requisiti.md` §3.

### D-15 — Rilevamento encoding

**Deciso (2026-12-09)**: `encoding_rs` + `chardetng` (ADR-0010). `chardet`
Python resta solo come oracolo nei test; le divergenze vanno registrate in
`docs/divergenze.md` con un fixture. In caso di ambiguità non si sceglie un
encoding distruttivo: UTF-8 stretto, poi il candidato con confidenza
sufficiente, altrimenti apertura in sola lettura con avviso.

---

## 3. Le decisioni reversibili (decidile e vai avanti)

Queste non meritano riunioni. Valori di default, da cambiare solo con dati:

| Decisione | Default | Perché va bene così |
|---|---|---|
| Linguaggio dei kernel | **Rust** | non è velocità (identica al C++): è che il core di domani è Rust e i kernel di oggi sono il core di domani |
| Regex | `regex`, `fancy-regex` per lookaround/backref | tempo lineare garantito; l'alternativa (RE2/Hyperscan) è più lavoro |
| Diff | `imara-diff` | veloce, licenza permissiva, output verificabile contro `difflib` |
| Terminale | `alacritty_terminal` + `portable-pty` | maturo, nessuna WebView |
| PDF | `pdfium` dinamico + `hayro` fallback | licenza compatibile (PyMuPDF è AGPL) |
| Encoding | `encoding_rs` + `chardetng` | discendenza Mozilla, licenze ok |
| Errori | `thiserror` per crate, `anyhow` solo nei binari | standard |
| Async | `rayon` per CPU, `tokio` per I/O; il core del buffer è sincrono | l'async ai bordi, non ovunque |
| i18n | **restare sul JSON attuale** a parità | Fluent non porta beneficio utente e costa una revisione completa delle traduzioni |

---

## 4. Tagli approvati

Nessuno, al momento. Le proposte sono in `requisiti.md` §10 e attendono il
maintainer. Quando una viene approvata, si copia qui con: funzione, cosa si perde,
motivazione, data, chi ha approvato, e la voce corrispondente del ledger passa a
`cut`.

---

## 5. Registro delle decisioni (ADR)

Ogni decisione irreversibile ha un ADR in `docs/adr/NNNN-titolo.md`, con:
contesto, opzioni considerate, decisione, conseguenze, come si verifica, come si
annullerebbe (se possibile).

Esistenti:

- [ADR-0001](adr/0001-requisiti-prima-del-linguaggio.md) — requisiti prima del linguaggio
- [ADR-0002](adr/0002-fase-0-estensioni-pyo3.md) — Fase 0: kernel nativi dietro l'API Python
- [ADR-0003](adr/0003-tui-prima-del-desktop.md) — TUI come primo frontend
- [ADR-0004](adr/0004-compatibilita-bidirezionale.md) — formati 2.x bidirezionali durante la sovrapposizione
- [ADR-0005](adr/0005-licenza-apache-2.0.md) — una sola licenza per tutto il repository: Apache-2.0
- [ADR-0006](adr/0006-desktop-gpui-kit.md) — desktop-first con gpui-kit (superato da ADR-0007)
- [ADR-0007](adr/0007-desktop-iced.md) — desktop con iced 0.14
- [ADR-0008](adr/0008-full-rust-senza-convivenza.md) — full Rust, senza convivenza 2.x (D-01, D-02, D-05)
- [ADR-0009](adr/0009-buffer-rust.md) — buffer, offset e multicursore (D-03)
- [ADR-0010](adr/0010-encoding-rust.md) — encoding in Rust (D-15)
- [ADR-0011](adr/0011-nome-oxipad.md) — il nuovo editor si chiama OxiPad
- [ADR-0012](adr/0012-plugin-abi-json-wasmi.md) — ABI plugin JSON su wasmi
- [ADR-0013](adr/0013-menu-nativo-oxipad.md) — menubar nativa OxiPad al posto del dump 2.3.0
