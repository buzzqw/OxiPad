# Menubar: confronto NotePadPQ 2.3.0 ↔ OxiPad

> 2026-12-10. Decisione: [ADR-0013](../adr/0013-menu-nativo-oxipad.md).
> Codice: `crates/oxi-desktop/src/menu.rs` (modello), `menu_view.rs` (resa),
> `textops.rs` (operazioni sul testo).

## 1. Situazione di partenza

OxiPad mostrava il dump della `QMenuBar` di NotePadPQ (`fixtures/ui/menubar.json`):
13 menu e 494 voci, ma `run_action` ne gestiva **~20** (New, Open, Save, Save As,
Undo, Redo, Close/Others/All, Preferences, File Browser, Build/Terminal panel,
Terminal, Preview, Quit). Le altre ~470 scrivevano "Azione non ancora collegata".

Problemi di usabilità, oltre alla completezza:

| Problema | Effetto |
|---|---|
| Voci morte | l'utente non sa cosa funziona |
| Etichette dell'export rovinate | `Build  Terminal Panel`, `Find  Replace in Directory` (`&&` perso), `No results found for ""` |
| Voci Qt/Python fuori posto | `About Qt...`, `Support the Project (PayPal)`, `○ Fallback Python LaTeX attivo`, menu `Windows` vuoto |
| Spunte congelate | ✓ preso dallo snapshot Qt, non dallo stato reale (a capo, minimappa, barre) |
| Scorciatoie false | `Find...` mostrava Ctrl+Shift+F (che apre Cerca nei file), F1 "Context Help" faceva hover LSP, Ctrl+Alt+L "Toggle task" cambiava linguaggio |
| Tendina nel posto sbagliato | x = indice × 96 px: con LaTeX nascosto, Aiuto si apriva sotto il vuoto |
| Hover condiviso | il percorso `[i]` valeva sia per la barra sia per la prima voce del menu |
| Larghezza fissa 380 px | menu e sottomenu fuori finestra, nessuno scroll |
| Nessuna tastiera | niente F10, frecce, Invio, Esc |
| Resa | trasparente (`Shadow` di tiny-skia disegnata sopra il riquadro), colonne non allineate |
| Lingua | menu in inglese, resto dell'interfaccia in italiano |

## 2. Nuova struttura

169 voci foglia (con un documento LaTeX aperto), tutte eseguibili. Spunte e
abilitazioni vengono dallo stato; voci non applicabili sono grigie (Salva senza
documento, Taglia senza selezione, Commenta in testo semplice, ecc.).

| Menu | Contenuto |
|---|---|
| **File** | Nuovo, Nuovo da modello (LaTeX article/beamer, Markdown, Typst, HTML, Python, Rust, Bash), Apri, File recenti (+ Svuota), Salva, Salva con nome, Salva tutto, Ricarica dal disco, Chiudi / gli altri / tutti, Esci |
| **Modifica** | Annulla/Ripeti, Taglia/Copia/Incolla, Cronologia appunti, Seleziona tutto, Duplica/Elimina/Sposta su/giù/Unisci righe, Commenta/decommenta (prefisso per linguaggio), Rientro +/−, Data/ora, Copia percorso/nome, Preferenze |
| **Testo** | MAIUSCOLO, minuscolo, Iniziali, Inverti; spazi finali, tab↔spazi; Ordina righe (6 modi), duplicati, righe vuote |
| **Cerca** | Trova, Successivo/Precedente (F3), Sostituisci nel file (nuovo), Cerca/Sostituisci nei file, Vai alla riga (nuovo, `riga[:colonna]`), Palette |
| **Visualizza** | Barre, numeri di riga, a capo, minimappa, tema scuro (spunte reali), Pannello laterale ▸ / inferiore ▸ con la scheda attiva spuntata, Zoom +/−/0 |
| **Documento** | Linguaggio ▸ (15 modalità, radio), Sola lettura, Conteggio parole |
| **LaTeX** *(solo .tex)* | Sezioni, Stile carattere, Ambienti, Matematica, Riferimenti, Inserisci, Commenti magici — racchiudono la selezione o mettono il cursore dentro |
| **Markdown** *(solo .md)* | Grassetto, corsivo, barrato, codice, titoli, elenchi, attività, citazione, link, immagine, blocco codice, tabella, linea |
| **Compila** | Compila (F7, F6 alias), Motore ▸, Anteprima (F12), SyncTeX, LSP (diagnostica, completamento, hover), Terminale |
| **Plugin** | un sottomenu per plugin integrato/WASM con i suoi comandi, Pannello plugin |
| **Finestre** | documento precedente (Ctrl+Tab), elenco dei documenti aperti con Alt+1…9 |
| **Aiuto** | Scorciatoie da tastiera (generate dal menu), Palette, Informazioni |

Regola per le operazioni sulle righe: senza selezione agiscono sulla riga del
cursore; ordinamento, duplicati e righe vuote sull'intero documento (la riga di
nota in cima ai gruppi del menu Testo lo dice). Ogni operazione è un solo passo
di annullamento.

## 3. Resa (stile Qt Fusion, come NotePadPQ)

- Barra piatta alta 26 px; la voce aperta è su blu pieno `#308cc6` con testo
  bianco, l'hover è una velatura dello stesso blu; la tendina si apre sotto il
  titolo giusto, attaccata alla barra.
- Tendina ad angoli vivi, bordo di 1 px, righe da 25 px evidenziate da bordo a
  bordo; colonna di sinistra sempre riservata (come Qt) con icona, casella di
  spunta ☑/☐ o pallino radio per i gruppi esclusivi (scheda dei pannelli,
  linguaggio, motore LaTeX, documento attivo); scorciatoie allineate a destra;
  freccia `▸` per i sottomenu.
- Larghezza calcolata dal contenuto (180–520 px); sottomenu attaccati al bordo
  destro o, se non c'è spazio, a sinistra; spostati in alto se escono dal fondo;
  scroll se più alti della finestra.
- Colori Breeze chiaro/scuro; ombra finta (vedi ADR-0013 su `Shadow`).
- Tastiera: F10 apre, ↑↓ scelgono (saltano separatori e disabilitate), → apre
  sottomenu o passa al menu dopo, ← torna, Invio esegue, Esc chiude un livello.
- La barra resta cliccabile con un menu aperto; l'hover cambia menu.

## 4. Collaudo

`crates/oxi-desktop/src/menu_audit.rs`, eseguito da `cargo test`:

- `every_menu_item_works`: per **ogni** voce foglia (240 con i documenti di
  prova: anche file recenti, finestre e comandi dei plugin) crea uno stato nuovo
  con documenti veri in una cartella temporanea, controlla che la voce sia
  abilitata, la esegue con un mini-runtime che esegue davvero i task (latexmk,
  synctex, texlab, git, rustfmt; appunti e dialoghi simulati) e verifica
  l'effetto: testo atteso, file su disco, PDF prodotto, salto SyncTeX,
  completamenti LSP, annullabilità in un passo, ecc. Il `match` sulle azioni è
  esaustivo: una voce nuova senza verifica non compila.
- `every_shortcut_reaches_its_item`: ogni scorciatoia mostrata attiva la sua
  voce (o non fa nulla se la voce è disabilitata); Ctrl+Z/Y/A arrivano
  all'editor.
- `keyboard_navigation_runs_items`: F10, frecce, sottomenu, Invio, Esc.
- Il test è stato verificato rompendo apposta due voci: le ha segnalate.
- Nessun dato esce dalla macchina: i plugin di rete puntano a porte locali
  chiuse (verificano il percorso fino alla connessione e l'errore spiegato).
- Se un programma esterno manca la voce risulta **SALTATA** nel resoconto, mai
  silenziosamente superata.

Difetti trovati e corretti dal collaudo (preesistenti, prima nascosti):

| Difetto | Effetto |
|---|---|
| I plugin con risultato `output` venivano rifiutati ("non ha restituito `replacement`") | 10 comandi sempre in errore: git ×4, dump esadecimale, REST, Wikipedia, LanguageTool, anteprima tabella, AI, database, FTP, Markdown→HTML. Ora il resoconto appare in un riquadro |
| Il plugin Git non riceveva la cartella di lavoro | tutte le voci Git fallivano; ora usa la cartella del documento |
| `rustfmt --emit stdout` antepone `percorso:` al codice | "Formatta con rustfmt" avrebbe inserito il nome del file temporaneo nel documento |
| La compilazione non passava `-synctex=1` | "SyncTeX: mostra nel PDF" non poteva funzionare dopo una build di OxiPad |
| Trova precedente senza ricerca attiva andava alla prima occorrenza | ora va all'ultima prima del cursore |

## 5. Funzioni della 2.3.0 non ancora nel menu

Non compaiono finché non esistono (ADR-0013). Elenco per riprenderle:

- **File**: Apri file selezionato, Diff con il salvato, Ripristina come, Proprietà,
  Stampa/Anteprima/Imposta pagina, Genera PDF, Esporta come.
- **Modifica**: multicursore (seleziona occorrenza successiva/tutte, cursori sopra/sotto,
  numeri incrementali) — dipende da ADR-0009.
- **Testo**: Grassetto/Corsivo generici, Avvolgi in ambiente (Alt+E), Allinea
  tabella, Converti in tabella, Smart indent, Editor a colonne, Inserisci a capo,
  Wrap lines, Formatta documento (parziale via plugin formatter).
- **Righe**: ordinamento con dialogo, casuale, rimuovi righe uniche, rimuovi
  ogni N-esima riga.
- **Cerca**: Go to anything (file/simbolo), Quick search bar, Cerca nei documenti
  aperti, Vai a parentesi/ambiente corrispondente, Segnalibri.
- **Visualizza**: personalizza toolbar, toolbar linguaggio, margine di folding,
  spazi/fine riga visibili, minimappa hover, Project Manager, pannello caratteri,
  riferimenti LaTeX globali, vista divisa (8 voci), modalità focus/macchina da
  scrivere/testo semplice, Git gutter e blame.
- **Documento**: auto-indent, chiusura automatica parentesi, controllo ortografico
  e dizionari, tipografia smart, focus paragrafo, tipo/larghezza rientro, BOM,
  `tail -f`, **cambio encoding e fine riga**, clona documento, fold/unfold,
  marcatori, task, TOC/wikilink/backlink Markdown, frequenza parole, obiettivo
  di scrittura.
- **Strumenti**: macro (6 voci), gestore sessioni, confronta file (c'è il plugin
  diff con appunti), selettore colore, tester regex, convertitore numerico,
  statistiche colonna, lorem ipsum, converti testo, editor scorciatoie, ricarica
  configurazione, apri terminale qui.
- **Build**: Run/Build/Build&View separati, Stop, profili, errore successivo/
  precedente, opzioni pulizia aux/synctex/draft/auto-tool, build on save/while
  editing, errori unificati, LSP: vai a definizione, riferimenti, rinomina,
  formatta.
- **LaTeX**: \documentclass/usepackage guidati, inserisci immagine/tabella
  (dialoghi), promuovi/declassa sezione, Box, dimensioni font, spaziature,
  accenti, changes, bibliografia/BibTeX wizard e strumenti `.bib`, riferimento
  a label successiva/precedente, modifica tabelle, strumenti progetto (palette
  simboli, dashboard, ricette, toolchain, ChkTeX, indici/glossari).
- **Aiuto**: guida contestuale, manuale, aggiornamenti.

Priorità suggerite (frequenza d'uso × costo basso): cambio encoding/fine riga,
segnalibri, vai a parentesi corrispondente, promuovi/declassa sezione, errore
successivo/precedente, Stop build, spazi visibili.
