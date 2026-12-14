# 0018 — Spezzare `main.rs` per funzione, spostando senza riscrivere

- **Stato**: accettato
- **Data**: 2026-12-14
- **Decisori**: maintainer
- **Requisiti toccati**: A-04 (`claude-oxipad.md`)

## Contesto

`crates/oxi-desktop/src/main.rs` era arrivato a 29 131 righe. Dentro c'erano:

- `State`, con 3 839 righe di metodi;
- l'enum `Msg`, con 439 varianti;
- `update_inner`, un unico `match` di 5 333 righe con 441 rami;
- `run_action`, di 2 121 righe;
- tutte le viste dei dialoghi e dei pannelli.

Ogni revisione richiedeva di scorrere decine di migliaia di righe. Le
modifiche concorrenti allo stesso file entravano in conflitto, e trovare
il codice di un dialogo voleva dire cercarlo per nome in tutto il file.

Una riscrittura (un `Msg`, un `update` e una `view` per area, in stile
componente) è il punto d'arrivo giusto. Fatta tutta insieme, però,
toccherebbe ogni riga di logica e romperebbe la regola 3 di `AGENTS.md`:
non riscrivere codice che funziona.

## Opzioni

| Opzione | Pro | Contro | Costo |
|---|---|---|---|
| A. Lasciare tutto in `main.rs` | Nessun lavoro | Il problema cresce a ogni funzione nuova | 0 |
| B. Riscrivere per componenti (`Msg` per area, `update`/`view` per area) | Confini netti, tipi per area | Tocca tutta la logica, rischio di regressioni, settimane | Alto |
| C. Spostare i blocchi così come sono in moduli figli (`use crate::*`), poi migrare per area verso B | Zero cambi di logica, si fa in un'ora con uno script e il compilatore come verifica; B resta possibile area per area | I moduli vedono ancora tutto lo stato; `pub(crate)` su campi e funzioni spostati | Basso |

## Decisione

Si sceglie l'opzione **C**, in due fasi.

**Fase 1 (fatta il 2026-12-14).** I blocchi di primo livello di
`main.rs` passano così come sono in `crates/oxi-desktop/src/app/`:

- Ogni file comincia con `use crate::*;`. La radice li riprende con
  `use app::*;`, quindi i punti di chiamata e i test non cambiano.
- L'unica modifica al testo è `pub(crate)` davanti a funzioni, tipi,
  campi delle strutture e metodi spostati.
- Dove serve, `use iced::widget::column;` toglie l'ambiguità con la
  macro `column!` della libreria standard.

I file:

- **Viste:**
  - `layout.rs`: finestra, divisori, benvenuto, pannelli agganciati.
  - `panels.rs`: struttura, plugin, ricerca, foglio di calcolo, diagnostica.
  - `tabs_view.rs`: barre delle schede e vista divisa.
  - `status.rs`: barra di stato.
  - `canvas_widgets.rs`: barra di scorrimento, clic nel PDF, minimappa, vista editor.
  - `style.rs`: stili condivisi.
- **Dialoghi:**
  - `dialogs.rs`: conferme, prompt, palette, Vai a…, aiuto, cifratura.
  - `tool_dialogs.rs`: colori, scorciatoie, convertitori, regex, AI, temi.
  - `settings_dialog.rs`: Preferenze e Profili.
- **Funzioni:**
  - `preview.rs`: PDF, Markdown, SyncTeX.
  - `lsp.rs`: LSP, wikilink, LanguageTool, ortografia.
  - `terminal.rs`: terminale integrato.
  - `build_run.rs`: compilazione ed esportazione HTML.
  - `actions.rs`: `run_action`.
- **Metodi di `State`**, in blocchi `impl State` separati per argomento:
  `state_init`, `state_plugins`, `state_previews`, `state_latex`,
  `state_workspace`, `state_completion`, `state_documents`.
- **Rami di `update_inner`**, in sei gruppi:
  `update_menus`, `update_editor`, `update_tools`, `update_panels`,
  `update_build_pdf`, `update_search_lsp`.
  - Ogni gruppo espone `X_handles(&Msg) -> bool`, un `matches!` delle
    sue varianti, e `X(state, msg) -> Task<Msg>` con i rami originali.
  - `update_inner` chiede ai gruppi in ordine e tiene in fondo i 25
    rami rimasti.
  - Non ci sono guardie né rami `_`, e ogni variante sta in un solo
    gruppo: l'ordine di valutazione non cambia nulla.

**Fase 2 (area per area, quando si tocca un'area per altri motivi).**
L'area si porta al modello già usato da `find_dock`, `pdf_tab`,
`lt_panel` e `bib_editor`:

- un tipo `Edit` (o `Msg`) proprio;
- `Msg::Area(area::Edit)` nella radice;
- `update` e `view` nel modulo;
- stato dell'area in una struttura sua dentro `State`.

Le prime candidate sono i dialoghi degli strumenti, ognuno con 5–10
varianti `Msg` dedicate, e le Preferenze. La pila di modali di A-03 si
appoggia su questo passo.

**Fase 2, primo passo (2026-12-14): `utilities/`.** Nove dialoghi sono
moduli in `crates/oxi-desktop/src/utilities/`, ognuno con stato, `Edit`,
`update` e `view`:

- `color_picker`, `regex_tester`, `number_converter`, `lorem`,
  `text_converter`, `column_stats`;
- `keybinding_editor`, `crypto_dialog`, `sort_dialog`.

Le loro 59 varianti di `Msg` sono diventate 9 (`Msg::ColorPicker(..)`,
`Msg::Keybinding(..)`, …). Il `match` di ogni `update` è di nuovo
esaustivo: il compilatore segnala un `Edit` senza ramo.

Lo spostamento è fatto da uno script, che non riscrive niente. Cambia
solo i percorsi dei messaggi, e una variante passata come funzione
diventa una chiusura (`|value| Msg::ColorPicker(Edit::Input(value))`).
Lo stato resta un campo `Option<…>` di `State`, con i campi
`pub(crate)`: l'incapsulamento vero è il passo successivo.

**Fase 2, secondo passo: Preferenze.** `utilities/preferences.rs` ha la
vista del dialogo, `cancel_preferences` e le 26 varianti `Settings*` del
dialogo, ora `Msg::Preferences(preferences::Edit)`. `SettingsLeftWidth`
regola la larghezza della barra laterale e resta nella radice. In
`app/settings_dialog.rs` restano le righe di impostazione, che usano
anche gli altri dialoghi, e i Profili di compilazione.

Regole per il codice nuovo:

- Niente funzioni nuove nella radice `main.rs` se esiste il file d'area.
- Un messaggio nuovo va nel gruppo della sua area, sia nel `matches!`
  di `_handles` sia nel `match`. Lo controlla il test descritto sotto
  «Verifica».

## Conseguenze

- `main.rs` scende da 29 131 a circa 8 700 righe. Restano:
  - le dichiarazioni (`State`, `Msg`, i tipi dei dialoghi);
  - `main`, `update`, la coda di `update_inner`;
  - le funzioni di supporto non ancora assegnate;
  - i test.
- Il file più lungo di `app/` è `actions.rs`, con circa 2 100 righe.
  Si può spezzare allo stesso modo: `run_action` è un `match` su `Action`.
- **Cosa diventa più difficile:** il compilatore non segnala più come
  non esaustivo il `match` di `update_inner`, che ora finisce con
  `_ => unreachable!`. Lo sostituisce il test.
- **Cosa resta uguale:** i moduli vedono ancora tutto lo `State`.
  L'incapsulamento vero arriva con la fase 2.
- La compilazione incrementale non cambia molto: `oxi-desktop` resta un
  solo crate. Le revisioni e i conflitti invece sì, perché ogni modifica
  tocca il file della sua area.

## Verifica

- **Comportamento identico:**
  - stesse suite: 999 test verdi, sia in locale sia sul 134;
  - clippy `-D warnings` pulito.
- **Test `app::tests::update_groups_declare_exactly_their_messages`.**
  Legge i sorgenti con `include_str!` e verifica che:
  - le varianti dei rami di ogni gruppo coincidano con quelle del suo
    `_handles`;
  - nessuna variante compaia in due gruppi;
  - nessuna variante compaia sia in un gruppo sia nei rami rimasti in
    `update_inner`.

## Come si annulla

Con `git revert` del commit della fase 1. In alternativa, si incollano
i file di `app/` in fondo a `main.rs`: il testo è lo stesso, a parte
`pub(crate)`. Costo trascurabile finché la fase 2 non ha toccato
un'area.
