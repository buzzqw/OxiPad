# Verifica UI e menubar (2026-12-12)

Verifica indipendente della UI iced 0.14, con particolare attenzione alla
menubar custom (`menu.rs` / `menu_view.rs`), alla raggiungibilità delle voci e
alla resa reale. Base: branch `agent/verify4-20261210` (commit `127b82a`).

## Metodo

- Build `cargo build --profile fast -p oxi-desktop` nel worktree
  `/tmp/opencode/oxipad-verify4`.
- `Xvfb :104 -screen 0 1280x800x24`, `OXIPAD_HOME=/tmp/verify4-home*`,
  `xdotool` (focus, tasti, clic, drag) e `import` per gli screenshot.
  Il mouse viene spostato prima di ogni cattura (un frame di ritardo).
- Documenti: `samples/SADE.tex`, un Markdown di prova in `/tmp/verify4-docs`.
- Collaudo automatico: `cargo test --profile fast -p oxi-desktop` (93 test).
- Script riproducibile: `tools/ui_menu_smoke.sh` (Xvfb isolato, un fotogramma
  per ogni menu, palette, focus mode, anteprima; fallisce se il log contiene
  un panic).

## Risultato sintetico

- 93 test verdi; `notepadpq_parity` aggiornato a **454/464** voci coperte,
  2 mancanti (Ruby, YAML), 8 non applicabili.
- 13 menu presenti con un documento LaTeX (12 senza LaTeX/Markdown); il menu
  `Righe` c'è ed è fra `Testo` e `Cerca`, come richiesto.
- Foglie nel contesto di prova (5 tab, recenti, plugin): 526 con `.tex`,
  346 con `.md`. Il conteggio include le voci dinamiche (recenti, finestre,
  comandi dei plugin), quindi è maggiore delle 464 di NotePadPQ.
- Nessun panic nei log dell'app (`/tmp/verify4-app*.log` vuoti); P2
  (solo `update`, `fast`): p50 4,40 ms, p99 15,68 ms, max 21,79 ms.

## Matrice di verifica

| Menu | Foglie `.tex` | Aperto/resa | Note |
|---|---:|---|---|
| File | 41 | sì | recenti dinamici, modelli, stampa/PDF, proprietà |
| Modifica | 25 | sì | multicursore, righe, commenti, data/ora |
| Testo | 21 | sì | casi, ordinamenti, tab/spazi |
| Righe | 13 | sì | menu di primo livello, dialoghi |
| Cerca | 15 | sì | trova/sostituisci, palette, segnalibri |
| Visualizza | 44 | sì | pannelli, tema, focus, split, zoom |
| Documento | 77 | sì | linguaggio (35+), codifiche, EOL, BOM |
| Strumenti | 18 | sì | macro, sessioni, regex, terminale |
| LaTeX | 197 | sì | sottomenu alti (Sezionamento, Ambienti, …) |
| Markdown | 17 | sì (con `.md`) | formattazione e anteprima |
| Compila | 33 | sì | motori, LSP, build, terminale |
| Plugin | 31 | sì | comandi dinamici per plugin |
| Finestre | 5 | sì | tab attivi, Alt+1…9 |
| Aiuto | 6 | sì | scorciatoie, palette, manuale |

Verificati a mano: apertura con F10 e frecce, Esc, clic sulla barra, hover,
sottomenu al bordo destro, menu alti con scorrimento, caselle/radio,
scorciatoie mostrate, palette filtrabile, tema chiaro/scuro, focus mode,
split view, pannelli, statusbar, ricerca rapida, personalizzazione toolbar,
anteprima Markdown a destra, ridimensionamento e persistenza (`session.json`:
`right_open=true`, `right_width=500`).

## Difetti trovati e corretti

| # | Gravità | Difetto | Correzione | Test |
|---|---|---|---|---|
| 1 | Alta | Dopo un clic nell'editor, F10 apriva il menu ma le frecce muovevano il cursore: il canvas catturava i tasti anche con la tastiera dell'editor disattivata. | `crates/oxi-editor/src/view.rs:327` (`captures_keyboard`), guardia a `:399`. | `oxi-editor` test `keyboard_is_not_captured_while_a_menu_has_it`; verifica manuale F10+frecce. |
| 2 | Alta | Scrivere nella barra di ricerca rapida inseriva gli stessi caratteri anche nel documento (titolo con `*`, testo sporcato). | `crates/oxi-desktop/src/main.rs:9448` (disattiva la tastiera quando il campo prende il fuoco), `:4201` (`QuickSearchInput`), `:4209`/`toolbars.rs:567` (clic nel campo). | `menu_audit::quick_search_takes_the_keyboard_from_the_editor`; UI: query `Sezione`/`link`, titolo senza `*`. |
| 3 | Alta | Nelle tendine più alte della finestra le frecce spostavano l'evidenziazione fuori dall'area visibile (Documento › Linguaggio, LaTeX): voce raggiungibile solo col mouse. | `menu_view.rs:556` (`scroll_target`), `:577` (`menu_scroll_task`), `on_scroll` a `:389`; scorrimento minimo, non centratura. | `menu_view::tests::keyboard_navigation_scrolls_tall_menus`; UI: 33×↓ nel sottomenu Lingua, XML visibile. |
| 4 | Media | Dopo aver scorso una tendina alta, il sottomenu si apriva alla posizione non scorsa (fino a ~80 px sotto la riga). | `menu_view.rs:322`: offset = `MENU_PAD + item_offset - scroll`. | UI: LaTeX, rotella, hover su Sezionamento. |
| 5 | Media | Clic su un altro titolo mentre un menu era aperto: l'hover cambiava menu e il clic lo richiudeva. | `main.rs:3004` (`menu_hover_switch`): il clic successivo conferma il menu invece di chiuderlo. | UI: File aperto → clic su Visualizza. |
| 6 | Media | A 240 px (larghezza iniziale) le schede del pannello sinistro sbordavano sopra la scheda dell'editor e nascondevano la ×. | `main.rs:6199` (`left_tab_rows`), `:6209` (`left_panel`): 1/2/3 righe secondo la larghezza. | `main::tests::left_panel_tabs_wrap_before_overlapping_the_editor`. |
| 7 | Media | La palette mostrava solo 14 risultati: con più voci le frecce selezionavano comandi invisibili e Invio ne eseguiva uno non visto. | `main.rs:10898` (`palette_scroll_task`), lista in `scrollable` a `:10909`. | UI: 25×↓ su ~60 risultati, selezione visibile; filtro. |
| 8 | Media | Sotto ~870 px la barra dei menu sbordava e `Finestre`/`Aiuto` non erano più cliccabili. | `main.rs:2940`: dimensione minima finestra 900×480. | UI a 760/900 px; il log verifica solo l'avvio. |
| 9 | Bassa | `Documento › Set File Type › reStructuredText` era segnato «manca» benché il linguaggio esista. | `fixtures/ui/parity.tsv:192` e `PARITY_OK_MIN=454`. | `menu_audit::notepadpq_parity`. |

## Difetti aperti (non corretti)

| Gravità | Difetto | Dettaglio |
|---|---|---|
| Bassa | Il titolo resta con `*` dopo Annulla fino allo stato salvato. | `main.rs:3685` segna `modified=true` a ogni revisione; non c'è confronto con il testo su disco né una revisione «pulita». Riprodotto su `note.md` (343 byte prima e dopo Ctrl+Z). |
| Bassa | A 900 px l'orologio in alto a destra viene tagliato. | Con la dimensione minima i menu sono tutti raggiungibili; l'orologio è cosmetico. |
| Bassa | Restano 2 voci di parità: Ruby e YAML in `Documento › Linguaggio`. | Mancano i lexer in `oxi-syntax/src/languages.rs`; non è una correzione da verificatore UI. |
| Bassa | Anteprima a destra fino al 70% della finestra: a finestre piccole l'editor resta stretto. | Limite attuale di `Msg::Pointer` (`main.rs:5090` circa); valutare un minimo per l'editor. |
| — | IME, screen reader e accessibilità non testabili su Xvfb. | Servono un ambiente con IME e AT-SPI; la verifica automatica qui si ferma a tastiera e mouse. |

## Screenshot e log

- `/tmp/verify4-shots/`: sequenza completa (menu, sottomenu scorrevole,
  allineamento, palette, tema, focus, anteprima, ridimensionamento,
  ripristino, finestra stretta).
- `/tmp/verify4-smoke/`: artefatti dello script `tools/ui_menu_smoke.sh`
  (`00-avvio.png`, `10-menu-*.png`, `20-palette.png`, `30-focus.png`,
  `31-anteprima.png`, `app.log` vuoto).
- `/tmp/opencode/verify4-tests2.log`: 93 test verdi.
- Nota: il binario in `/home/azanzani/Progetti/OxiPad/target/fast/oxipad`
  era precedente al merge e mostrava 12 menu (senza `Righe`); tutte le prove
  sopra usano il binario ricostruito nel worktree.

## Limiti della verifica automatica

- Lo script apre i menu e cattura i fotogrammi, ma non fa OCR: non asserisce
  il testo delle voci né il numero di foglie. Quello lo fanno
  `every_menu_item_works` e `notepadpq_parity` sul modello.
- Il collaudo Rust non simula la resa iced (canvas, larghezze reali, clipping,
  scrollbar): i difetti 4, 5, 6, 7 e 8 sono stati trovati solo guardando la UI.
- I tempi misurati (P2) coprono `update`, non `view()` né il rendering
  tiny-skia: la latenza di digitazione end-to-end resta da strumentare.
- I test usano `OXIPAD_HOME` temporaneo; nessun dato utente è stato toccato.
