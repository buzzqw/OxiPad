# Handoff: menu OxiPad e parità con NotePadPQ

> Scritto il 2026-12-10 alla fine di una sessione interrotta per crediti.
> Destinatario: un agente AI che prosegue il lavoro. Leggi prima `AGENTS.md`,
> poi questo file, poi `docs/adr/0013-menu-nativo-oxipad.md` e
> `docs/analisi/menu.md`.

## Aggiornamento 2026-12-10 (sessione successiva)

- **Parità: 455/464** (8 non applicabili, **1 mancante**: `reStructuredText`).
  `PARITY_OK_MIN = 455`. La voce RST è documentata: il lexer copre i 32 alias
  esportati, ma Pygments accetta 927 alias arbitrari nei blocchi `.. code::`.
- Fatto in questa sessione: menu **Righe** completo; **Strumenti** (macro,
  sessioni, confronto file, colore, regex, numeri, statistiche, Lorem,
  converti testo, scorciatoie, terminale); **Documento** (auto-rientro,
  auto-chiusura, auto-indent su incolla, 12 codifiche verificate byte per byte,
  EOL/BOM, clone, task, TOC, wikilink, backlink, frequenza, obiettivo, rientro,
  tipografia, focus paragrafo, tail -f, fold, tipi di file); **File** (modelli,
  apri selezionato, diff, proprietà, pagina, stampa, PDF, export, recenti);
  **Testo** (markup, commenti, tabelle, colonne, wrap, smart indent, format);
  **Cerca** (segnalibri, vai a…, documenti aperti, parentesi); **Visualizza**
  (anteprima a destra, caratteri, refs LaTeX, whitespace/EOL, focus,
  typewriter, project manager, minimappa hover, git gutter/blame, split view,
  toolbar, ricerca rapida, fold margin); **Compila/Run** (build annullabile,
  profili, aux, draft, trigger, errori, LSP def/refs/rename/format); **LaTeX**
  (citazioni, BibTeX, tabelle, strumenti progetto); **Edit** (multicursore);
  **Aiuto**; **tipi di file** +18 linguaggi Pygments.
- **Prestazioni**: highlighter incrementale, tasto→fine draw **6,04 → 2,39 ms**
  p50 e **12,09 → 6,33 ms** p99 su LaTeX 1 MiB; outline con debounce
  **30,9 → 8,4 ms**. Misura e metodo in `docs/bench/typing-latency.md`; harness
  `tools/bench/bench_ui_latency.py`.
- **Verifica**: `cargo test --workspace` verde, `clippy --workspace
  --all-targets -- -D warnings` e `fmt --check` verdi; `every_menu_item_works`
  esegue ogni foglia con effetti reali; `notepadpq_parity` 455/464. Due
  verificatori indipendenti (V2 Cerca/Visualizza/Documento e V4 UI trasversale)
  hanno cercato difetti oltre il collaudo; i fix trovati (ricarica senza
  conferma, build su root, sessioni, permessi, HTTP, ecc.) sono già uniti.
- **Ancora aperte**: solo `reStructuredText`; restano da unire gli ultimi fix
  dei verificatori V2/V4 e poi push su `origin/master`.

## Stato al handoff (chiusura sessione 2026-12-10)

- **Master**: commit `17a2901` (merge `verify2`), **455/464** (8 n/a, 1
  mancante RST), pronto per il push finale di questa chiusura.
- **Test**: l'ultimo `cargo test --workspace` completo verde è precedente al
  merge `verify2`; il branch `verify2` riporta 481 test workspace verdi, 584
  voci di menu collaudate, 0 fallite. Il maintainer ha chiesto di eseguire la
  suite completa **alla fine**, quindi dopo questo handoff vanno rilanciati
  `cargo test --release --workspace`, `clippy`, `fmt`, ledger e parità.
- **Lavoro in corso (non unito)**:
  | Branch | Worktree | Scope | Ultimo commit |
  |---|---|---|---|
  | `agent/profiles-20261210` | `/tmp/opencode/oxipad-profiles` | **Segnalazione #1**: profili di compilazione completi come NotePadPQ (default Python/C/C++/LaTeX/Make/Bash/JS/Rust/Go, profili utente `build_profiles.json`, progetto `.notepadpq-build.json`, override per estensione, auto-selezione da estensione e `% !TeX program`, compile/run/build, env/hook, UI gestore profili) | `e5b443a` (snapshot WIP) |
  | `agent/verify4-20261210` | `/tmp/opencode/oxipad-verify4` | Verifica UI trasversale: voci/reachability, scorciatoie, menu, toolbar, palette, anteprima, persistenza | `b5d707a` (snapshot WIP) |
  I due worktree sono snapshot di lavoro **non finito**: rileggere il diff,
  completare, testare e unire uno alla volta. Se `/tmp` è stato svuotato, i
  branch con gli snapshot restano nel repository.
- **Rilievi aperti** (dettaglio in `docs/segnalazioni.md`): Trova/Sostituisci
  ancora solo letterale (regex/case/whole word/wrap/selezione/smart search);
  split con pannello “Untitled” quando si sposta l'unico tab; sync cursore non
  su spostamenti programmatici; segnalibri senza marcatore nel margine; plugin
  sincroni che possono bloccare la UI; verifica toolchain troppo permissiva;
  `% !TEX program` non usato per il motore; diagnostica build senza fallback
  sul root.
- **Ordine consigliato**: completare `profiles` (segnalazione #1, priorità del
  maintainer) → `verify4` → rilievi aperti → suite completa → push.

## 1. Obiettivo (richiesta esplicita del maintainer)

OxiPad deve avere **tutte le 464 voci di menu di NotePadPQ 2.3.0**, ognuna
**funzionante come in NotePadPQ**, con un aspetto da vero menu Qt. Il
maintainer chiede garanzie misurate (test), non stime. Lavora in italiano.

- NotePadPQ (riferimento, solo lettura): `/home/azanzani/Progetti/NotePadPQ`
  (Python/PyQt6). Menu in `ui/main_window.py` (`_build_menu_file`, `_edit`,
  `_text`, `_line`, `_search`, `_view`, `_document`, `_tools`, `_build`, ...),
  menu LaTeX in `ui/latex_menu.py`, barra LaTeX/Markdown in
  `ui/language_toolbar.py`, logica in `core/`, `editor/`, `ui/*.py`.
  Etichette italiane: `i18n/it.json`. Screenshot: `immagini/notepadpq0*.png`.
- **Replica il comportamento leggendo il codice Python** di ogni voce (testo
  inserito, cursore, messaggi, casi limite). Per il menu LaTeX è già stato
  fatto così: testi copiati da `latex_menu.py`.

## 2. Stato del repository

- Branch `master`, **niente è committato** dal commit `5532781`. Tutto il
  lavoro sotto è nel working tree. Il maintainer non ha ancora autorizzato
  commit, push né la rinomina del repository/cartella in "OxiPad" (vuole
  farla: `gh repo rename OxiPad`, poi aggiornare il remote e `docs/handoff.md`;
  la cartella si rinomina a sessione chiusa). **Chiedi prima di committare.**
- Verde all'ultima verifica: `cargo test --workspace` (387 test),
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`.
- Compilazione: profilo `fast` in `Cargo.toml` (ricompila in ~3 s);
  `./install.sh` usa `fast` e installa in `~/.local/bin/oxipad`;
  `PROFILE=release ./install.sh` per LTO piena (~5 min).
  `mold` provato: nessun guadagno (Rust 1.97 usa già lld).

## 3. Cosa è fatto (crates/oxi-desktop/src)

| File | Contenuto |
|---|---|
| `menu.rs` | Modello del menu: `enum Action` (ogni comando), `Context`, `Builder`, una funzione per menu, `build()`, `leaves()`, `Chord`/`action_for` (scorciatoie: unica fonte, il dispatcher da tastiera le legge da qui), `wrap_item`. Menu LaTeX identico a NotePadPQ. |
| `menu_view.rs` | Resa stile Qt Fusion (barra piatta, evidenziazione `#308cc6`, tendine ad angoli vivi, caselle ☑/☐ e radio, sottomenu ▸, larghezze dal contenuto), navigazione F10/frecce/Invio/Esc, orologio in alto a destra. |
| `toolbars.rs` | Barra principale (pulsanti piatti, gruppi) e barra LaTeX/Markdown come NotePadPQ, con pulsanti split ▾ (popup). |
| `textops.rs` | Operazioni pure sul testo → `Edit` (righe, maiuscole, commenti, wrap, insert/insert_env/insert_at_top/ref_to_label alla NotePadPQ, conversioni char↔byte). |
| `usage.rs` | Orologio e `RAM: … MB \| CPU: …%` in statusbar (`/proc/self`). |
| `menu_audit.rs` | **Collaudo** (vedi §4). |
| `main.rs` | `run_action` (match esaustivo), `State::edit_with`, overlay (vai a riga, sostituisci nel file, info), barra di scorrimento dell'editor (`ScrollbarProgram`), drag&drop file (`Msg::FileDropped`), popup barra, plugin con risultato `output` mostrato in riquadro, Git con cartella di lavoro, build con `-synctex=1`. |

Altro: `oxi-config/src/schema.rs` (chiavi `file/recent_paths`,
`view/lang_toolbar`), `settings.rs` (recenti, lang toolbar), `oxi-editor/src/view.rs`
(Alt+frecce e Alt+lettera non arrivano all'editor), `oxi-plugin/src/builtin.rs`
(rustfmt senza intestazione, `OXIPAD_WIKIPEDIA_API`), `paths.rs` (`TEST_HOME`).

Crate già pronti e verificati contro NotePadPQ da usare: `oxi-latex`
(structure: sezioni, delimitatori matematici, wrap; labels; checks; quickfix;
tabular), `oxi-bibtex`, `oxi-build`, `oxi-lsp`, `oxi-encoding`, `oxi-search`,
`oxi-regex`, `oxi-syntax`, `oxi-session`, `oxi-plugin`, `oxi-synctex`.

## 4. Come si verifica (obbligatorio per ogni voce nuova)

`cargo test -p oxi-desktop` (~1 min) esegue `menu_audit.rs`:

- `every_menu_item_works`: per ogni voce foglia crea uno stato con documenti
  veri in una cartella temporanea, controlla che la voce sia abilitata, la
  esegue con un mini-runtime che esegue davvero i task (latexmk, synctex,
  texlab, git, rustfmt; appunti e dialoghi simulati) e verifica l'effetto in
  `check()`. `setup()` prepara lo stato. Il match su `Action` è **esaustivo**:
  ogni azione nuova richiede una verifica reale. Oggi: 366 voci, 0 fallite.
- `every_shortcut_reaches_its_item`, `keyboard_navigation_runs_items`,
  `every_toolbar_button_works`, `dropped_files_open`.
- `notepadpq_parity`: legge `fixtures/ui/menubar.json` (export reale della
  QMenuBar di NotePadPQ) e `fixtures/ui/parity.tsv`
  (`voce NotePadPQ \t ok|manca|non-applicabile \t voce OxiPad o motivo`);
  ogni voce ha una riga, ogni `ok` esiste nel menu OxiPad; stampa le mancanti
  (`cargo test -p oxi-desktop notepadpq_parity -- --nocapture`).
  `PARITY_OK_MIN` (oggi 361) può solo salire: aggiornalo quando chiudi voci.
- Niente rete nei test (porte locali chiuse), niente dati utente: per prove
  manuali `OXIPAD_HOME=/tmp/...` + `Xvfb :99` + `xdotool` (serve
  `xdotool windowfocus` prima dei clic; gli screenshot sono un frame in
  ritardo: muovi il mouse prima di catturare). Mai `~/.config/oxipad`.
- Non usare `iced::Shadow`: con tiny-skia si disegna sopra il riquadro.

## 5. Cosa manca

**Parità: 268/464 presenti, 4 non applicabili, 192 mancanti.** Elenco esatto
dal test di parità. Per area:

- **Compila** (Build/Run): Esegui, Build&View, Stop (serve annullare la build:
  oggi `process::run` è bloccante dentro un Task), profili, errore
  successivo/precedente, opzioni pulizia aux (prima/dopo/adesso), synctex,
  bozza, strumenti ausiliari, build al salvataggio/durante/al cambio file,
  errori unificati, LSP definizione/riferimenti/rinomina/formatta.
  Più `LaTeX › Strumenti progetto` (ChkTeX & c., makeindex/glossaries/nomencl).
- **Documento** (~70): auto-indent, auto-chiusura parentesi, controllo
  ortografico (hunspell/enchant-2 installati), tipografia, focus paragrafo,
  rientro, BOM, tail -f, fine riga, codifiche (12), tipi di file (35: oggi 15
  modalità), clona, folding, marcatori, task, TOC/wikilink/backlink Markdown,
  frequenza parole, obiettivo di scrittura.
- **Strumenti**: il menu **non esiste**. Macro (6), sessioni, confronta file,
  colore, tester regex, convertitore numerico, statistiche colonna, lorem
  ipsum, converti testo, editor scorciatoie, ricarica configurazione,
  Preferenze (oggi in Modifica, in NotePadPQ è qui), terminale qui.
- **Righe**: in NotePadPQ è un **menu principale** (dopo Testo); in OxiPad le
  voci sono dentro Testo. Il maintainer lo ha segnalato: crearlo con tutte le
  voci (casuale, duplicati ordinati, righe uniche, ogni N-esima, dialogo).
- **File/Modifica/Testo/Aiuto**: modelli C/C++, JavaScript, LaTeX report; apri
  file selezionato; diff col salvato; proprietà; stampa/PDF/esporta;
  grassetto/corsivo/barrato per linguaggio; avvolgi in
  ambiente; allinea/converti tabella; rientro intelligente; editor a colonne;
  a capo righe; formatta documento; manuale; aggiornamenti; PayPal.
- **Cerca/Visualizza**: go to anything, cerca nei documenti aperti, parentesi
  corrispondente, segnalibri (4), personalizza barra, ricerca rapida, folding,
  spazi/fine riga visibili, minimappa hover, project manager, pannello
  caratteri, riferimenti LaTeX, vista divisa (8), focus/macchina da
  scrivere/testo semplice, Git gutter/blame.
- **LaTeX**: Scegli citazione…, BibTeX Wizard, Importa BibTeX, Modifica
  tabelle (6).

**Altre segnalazioni del maintainer ancora aperte:**
1. L'anteprima Markdown/PDF si apre in basso col terminale: deve stare **a
   destra**, ridimensionabile (meglio: pannelli spostabili come i dock Qt).
2. **Digitazione lenta** (tasto→lettera). Non ancora misurata end-to-end.
   Sospetti da verificare: `state.menus()` ricostruito a ogni frame (menubar,
   overlay, dispatcher), refresh outline/anteprima a ogni tasto senza
   debounce, renderer software tiny-skia a finestra intera, `listen_raw` per
   ogni movimento del mouse. Il benchmark esistente
   (`OXIPAD_P2_BENCH=1 target/fast/oxipad`: p50 1,46 ms in `fast`, 0,47 ms in
   release) non include `view()` né il rendering.
3. Pannelli/widget spostabili in generale.

## 6. Lavoro parziale dei subagenti (non unito, non verificato)

Sei subagenti hanno lavorato in parallelo e sono stati **fermati a metà**.
Il loro lavoro è in `~/Progetti/oxipad-lavoro-parziale/`:

| Patch | Area | Ultimo passo noto |
|---|---|---|
| `build-parziale.patch` | Compila + Strumenti progetto LaTeX | test parser LSP + integrazione texlab |
| `document-parziale.patch` | Documento | modifiche a `oxi-editor/src/editor.rs` (campi, tasti) |
| `tools-parziale.patch` | Strumenti | stava per lanciare i test |
| `text-parziale.patch` | File/Modifica/Testo/Righe/Aiuto | `LineOp` alla NotePadPQ |
| `view-parziale.patch` | Cerca/Visualizza + anteprima a destra | chiavi nello schema |
| `perf-parziale.patch` | Latenza digitazione | script e2e di misura |

Ogni patch è un diff **rispetto alla base** (working tree attuale =
`base.patch` + `untracked.tar` sopra il commit in `HEAD`). Le copie di lavoro
complete restano anche in `.claude/worktrees/agent-* (se la cartella è stata rinominata in ~/Progetti/OxiPad, i worktree vanno ricollegati con `git worktree repair`)` (stesso contenuto).
Istruzioni date ai subagenti: `BRIEF.md` nella stessa cartella (architettura,
regole, consegna) — riusabile.

Le patch sono **incomplete, non compilate né revisionate**: rileggile prima di
usarle. Per riprendere un'area: worktree nuovo (o `git stash` del lavoro
corrente evitato: lavora in copia), `git apply --index base.patch`,
`tar xf untracked.tar`, `git add -A`, poi `git apply --3way <area>-parziale.patch`,
completa, collauda. Unisci le aree una alla volta nel working tree principale
(`git apply --3way`; i conflitti sono quasi sempre aggiunte vicine
nell'enum `Action`, in `run_action`, in `check()`, in `parity.tsv`: tieni
entrambe le parti), rilanciando collaudo e parità dopo ogni unione.

## 7. Ordine consigliato

1. Chiedi al maintainer se committare lo stato attuale (rende più semplici
   worktree e unioni).
2. Anteprima a destra ridimensionabile e latenza (le due richieste più sentite).
3. Menu Righe e Strumenti (assenti come menu interi).
4. Compila, Documento, poi Cerca/Visualizza, File/Modifica/Testo, LaTeX.
5. A ogni blocco: collaudo verde, `parity.tsv` aggiornato, `PARITY_OK_MIN`
   alzato, `docs/stato.md` aggiornato con i numeri.
