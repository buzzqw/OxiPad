# Ispirazioni da Zed — documento ciclico

> Creato il 2026-12-12 su richiesta del maintainer. Ciclo: studiare il
> sorgente di Zed (`github.com/zed-industries/zed`, GPL-3.0: si adottano
> **meccanismi e formati**, mai codice — OxiPad è Apache-2.0), scrivere qui
> cosa si può imparare restando fedeli allo spirito di NotePadPQ 2.3.0
> (editor testuale classico, finestra singola, LaTeX-centrico, offline,
> nessun account/telemetria/collaborazione/IA), implementare le lacune,
> rigenerare il documento su ciò che resta, e iterare finché la lista
> delle cose **azionabili e coerenti con lo spirito** è vuota.
>
> Stato per voce: `presente` (già in OxiPad) · `ciclo 1` · `ciclo 2` ·
> `fuori spirito` (decisione motivata) · `rimandato` (serve ADR/struttura).

## Criteri di filtro (spirito NotePadPQ)

Accettiamo: velocità percepita, navigazione rapida, robustezza del nucleo
testo, trasparenza della configurazione su file, strumenti locali.
Rifiutiamo: collaborazione/multiplayer, cloud, telemetria, agenti IA,
marketplace, auto-aggiornamento silenzioso con riavvio forzato,
superficie IDE che sposti il centro di gravità dall'editor di testo.

## 1. Nucleo editor (da `crates/editor`, `crates/text`, `crates/rope` di Zed)

| Voce | Idea Zed | Stato OxiPad | Decisione |
|---|---|---|---|
| Indice righe incrementale + summary per pezzo | `TextSummary` su `SumTree`: niente scansioni O(file) | `apply()`/`line_starts()` materializzano tutto (`oxi-text/src/lib.rs:294`) | **ciclo 2** (assistant: crate `oxi-text`) |
| Raggruppamento temporale undo (300 ms) + barriere | `History.group_interval`, `suppress_grouping` | stack piatto, 1 step per `apply()` | **ciclo 1** |
| Colonna-obiettivo orizzontale per ↑/↓ | `SelectionGoal::HorizontalPosition(f64)` | solo colonne display | **ciclo 2** |
| Diagnostiche ancorate che seguono gli edit | `Anchor` + `DiagnosticSet` | range byte piatti che derivano | **ciclo 2** |
| Wrap incrementale per riga editata | `WrapMap.splice` solo righe toccate | ricostruzione O(file) a ogni edit | **ciclo 2** (serve indice righe) |
| Cache righe formattate (layout once, paint many) | `ShapedLine` per frame solo viewport | ridisegno + hash per frame | rimandato (iced, misura prima) |
| IME: composizione = una transazione | `ime_transaction` | commit come insert normali | **ciclo 2** |
| Albero di undo / undo selettivo | `UndoMap` (serve alla collaborazione) | stack limitato | **fuori spirito** (stack + grouping basta) |
| Inlay hints come layer del display map | `InlayMap` | assenti | rimandato (LSP one-shot; rivalutare con LSP persistente) |
| Font fallback stack + cache larghezze | `TextSystem.fallback_font_stack` | famiglia singola, cella = 0,6×font | rimandato (misure su CJK prima) |

## 2. Navigazione e linguaggio (da `crates/fuzzy`, `crates/project_symbols`, `crates/breadcrumbs`, `crates/task`, `crates/snippet_provider`)

| Voce | Idea Zed | Stato OxiPad | Decisione |
|---|---|---|---|
| Scorer fuzzy vero (sottosequenza, bonus confini `/ _ - camel`, smart-case) | `matcher.rs` con `CharBag` | solo substring di parole (`main.rs:20467`, `:20641`); scorer esiste ma solo per `\cite` | **ciclo 1** (nuovo crate `oxi-fuzzy` + wiring palette/goto) |
| Breadcrumbs toggleabili | header simbolo-contenente-cursore | assenti, outline laterale | **ciclo 2** (default off) |
| Outline: preselezione simbolo al cursore + preview senza spostare caret | `crates/outline` | pannello persistente, click salta | **ciclo 2** (preselect S, preview M) |
| Simboli workspace (one-shot LSP) | `workspace/symbol` | solo LaTeX/Markdown locali | **ciclo 2** |
| Code actions in lista (mai auto-apply) | `textDocument/codeAction` | assenti | **ciclo 2** |
| Scelta multi-risultato goto-definition cliccabile | locations preview | apre il 1º + dump testuale | **ciclo 2** |
| Probe server LSP con hint «installa X» | `check_if_user_installed` | errore di spawn grezzo | **ciclo 2** (S) |
| Server LSP persistenti + auto-download | `LspStore` + adapter per-linguaggio | one-shot per richiesta | rimandato — serve ADR (cambia carattere offline/spawn-on-demand) |
| `tasks.json` utente (`.oxipad/tasks.json`, interop `.zed/tasks.json`) | `TaskTemplate` + variabili `$ZED_*` | solo discovery euristica + profili build | **ciclo 1** (parser in `oxi-build`, wiring dopo) |
| Snippet: variabili popolate, mirror veri, scelte `${1\|a,b\|}` | grammatica LSP completa | variabili sempre vuote (`completion.rs:1343`), niente mirror/choices | **ciclo 1** (variabili + mirror; scelte in ciclo 2 se servono) |
| `.editorconfig` rispettato + shebang→linguaggio | merge editorconfig/modeline | solo impostazioni globali | **ciclo 1** (parser in `oxi-config`, wiring dopo) |
| Pannello Problems raggruppato per file/severità | `ProjectDiagnosticsEditor` (no multibuffer) | lista piatta nel pannello build | **ciclo 2** |

## 3. Workspace, Git, terminale, config (da `crates/workspace`, `crates/git_ui`, `crates/terminal_view`, `crates/settings`, `crates/auto_update`)

| Voce | Idea Zed | Stato OxiPad | Decisione |
|---|---|---|---|
| Resize PTY dal pannello reale | `master.resize` | 24×100 fisso mai ridimensionato | **ciclo 1** |
| Link cliccabili `file:riga:col` nel terminale | regex + open | assenti | **ciclo 1** |
| Colori ANSI nel terminale (parser span limitato) | grid Alacritty | stripping totale | **ciclo 2** (M) |
| Tab/schede terminale multiple | `TerminalPanel` | sessione singola | rimandato (costo/beneficio) |
| Aggiornamento: progresso, verifica `.sha256`, `.bak`, riavvio | `auto_update` state machine | download in memoria, solo size, prompt INSTALLA | **ciclo 1** (progress+sha256+bak; riavvio: ciclo 2) |
| Polling aggiornamenti in background | orario, opt-out | solo manuale (scelta maintainer) | **fuori spirito** come default; eventuale check-only opt-in = ciclo 2 |
| Apri `settings.toml` nell'editor + reload a cambio mtime | settings JSON watched | solo dialog GUI | **ciclo 2** |
| Report chiavi sconosciute per nome al load | registry `KeySpec` esiste | fallback silenzioso + nota | **ciclo 2** (S–M) |
| Scheda Git (staged/unstaged, stage file) + branch in status bar | `git_panel`, branch picker | report testuale in popup, parser già pronti | **ciclo 2** |
| Blame ricco: sha/data/oggetto, linea corrente in status bar | `blame_ui` | solo autore inline | **ciclo 2** (S–M) |
| Staging per-hunk dal gutter | `PendingHunk` | assente | rimandato (L, modello diff nuovo) |
| Zoom pannello + doppio-click splitter = reset | dock zoom | pannelli ridimensionabili, niente zoom/reset | **ciclo 2** (S) |
| Dock mobili tra i lati | `Dock` osserva settings | lati fissi | **fuori spirito** (complessità, poco guadagno classico) |
| Toast con azione + auto-hide + dedup | `ToastLayer`/`NotificationId` | singola stringa `status` sovrascritta | **ciclo 2** (M) |
| Tab Benvenuto al primo avvio vero | onboarding page | tab vuoto | **ciclo 2** (M) |
| Ricerca progetto: regex/whole-word toggle, cronologia campi, live debounce | `ProjectSearch` (no multibuffer) | solo case toggle, niente cronologia | **ciclo 2** |
| Keymap su file con contesti + `unbind` | `keymap.json` a sezioni | override chord solo-menu in TOML | rimandato (M–L, consolidamento dispatch) |
| Temi: token `bg`/stili, modo «segui sistema», anteprima | `Theme` token completi | solo `fg`, 17 temi + utente | **ciclo 2** (M) |
| Collaborazione, telemetria, agenti IA, marketplace estensioni | cuore della piattaforma Zed | assenti per scelta | **fuori spirito** |

## 4. Note di licenza e metodo

Zed è GPL-3.0-or-later; OxiPad è Apache-2.0. Si reimplementano
*algoritmi, formati e comportamenti* (scorer fuzzy in stile Zed, formato
task, grammatica snippet LSP) leggendo le idee, non trascrivendo codice.
Per i formati con specifica pubblica (LSP snippet grammar, editorconfig)
la specifica è la fonte, non il sorgente Zed.

## 5. Esito ciclo 1 (da compilare a implementazione avvenuta)

- Crate `oxi-fuzzy` + wiring palette/goto-anything: ☐
- Undo con raggruppamento 300 ms: ☐
- Parser `.editorconfig` in `oxi-config`: ☐
- Parser `tasks.json` in `oxi-build`: ☐
- Snippet: variabili popolate + mirror: ☐
- Terminale: resize PTY + link `file:riga`: ☐
- Aggiornamento: `.sha256` + backup `.bak` + progresso: ☐
