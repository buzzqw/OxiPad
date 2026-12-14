# 0019 — Interfaccia tradotta per testo italiano, al momento del disegno

- **Stato**: accettato
- **Data**: 2026-12-14
- **Decisori**: maintainer
- **Requisiti toccati**: T-01 (`claude-oxipad.md`), ADR 0015

## Contesto

NotePadPQ traduce tutta l'interfaccia: `tr("chiave")` su circa 1 900
chiavi, in sei lingue (it, en, de, es, fr, pl). OxiPad aveva le stesse
tabelle in `assets/i18n/*.yaml`, più ru, zh e hi, ma le usava solo per
i menu e i tooltip.

Tutto il resto era italiano scritto nel codice:

- dialoghi, pannelli e pulsanti;
- la barra di stato;
- circa 2 300 stringhe, sparse in circa 1 200 chiamate a `text()`, più
  segnaposto, caselle e circa 600 messaggi di stato formattati con
  `format!`.

La nota nelle Preferenze lo diceva: «il resto dell'interfaccia resta in
italiano».

Il piano (T-01) proponeva un `tr!` con chiavi verificate in compilazione.
Vuol dire riscrivere ogni punto di chiamata, cioè migliaia di modifiche.
Le chiavi dei messaggi formattati, poi, andrebbero inventate una per una.

## Opzioni

| Opzione | Pro | Contro | Costo |
|---|---|---|---|
| A. `tr!(chiave)` in compilazione | Errore di compilazione se una chiave manca | Tocca ~1 800 punti di chiamata; nomi di chiave da inventare; i messaggi formattati vanno riscritti | Alto |
| B. Testo italiano come chiave (modello gettext), tradotto dove si disegna | Nessun punto di chiamata da cambiare; i menu già fanno così; i messaggi formattati si riconoscono dal modello | Nessun controllo in compilazione: servono un test e uno strumento | Basso |
| C. Lasciare l'interfaccia in italiano | — | OxiPad inutilizzabile per chi non legge l'italiano; sotto upstream | — |

## Decisione

Si sceglie l'opzione **B**.

- **I wrapper.** Nella radice del crate, `text()` e `text_input()`
  avvolgono quelli di iced e passano il testo da `i18n::tr`. Tutti i
  moduli li ricevono già con `use super::*` / `use crate::*`.
  - Le etichette delle caselle, i `radio` e le scelte delle Preferenze
    (`choice_row`) chiamano `tr` esplicitamente.
  - Per le scelte, il valore salvato resta italiano; solo l'etichetta è
    tradotta.
- **`i18n::tr(testo)`.**
  - Prima cerca il testo esatto.
  - Poi prova i **modelli**, cioè le stringhe con segnaposto (`{}`,
    `{nome}`, `{:.1}`). Il testo fisso fa da ancora e i valori catturati
    si rimettono nella traduzione. Un valore che è a sua volta un
    messaggio («6 caratteri» dentro «(selezione: …)») si traduce anche
    lui, un livello sotto.
  - Un modello vale solo se il suo testo fisso ha almeno tre lettere e
    non ci sono due segnaposto attaccati.
- **Da dove vengono le traduzioni:**
  1. Le tabelle di upstream, indicizzate per valore italiano. Per
     l'interfaccia vincono le chiavi `button.`, `dialog.`, `label.` e
     `msg.` su `action.` e `menu.`: «Annulla» di un dialogo è «Cancel»,
     non l'«Undo» del menu.
  2. La nuova `assets/i18n/ui.en.yaml`: 1 770 testi di OxiPad
     (italiano → inglese).
  - In inglese la tabella OxiPad viene prima. Nelle altre lingue viene
    prima upstream e l'inglese fa da riserva, che per un lettore tedesco
    è meglio dell'italiano.
  - Le «&&» di Qt tornano «&».
- **Lingua per thread.** La lingua attiva vive in un `thread_local`, che
  l'`update` della radice aggiorna a ogni messaggio (costa un confronto),
  e così anche `State::new`. I test in parallelo non si disturbano. In
  `cfg(test)`, `effective_language` ignora `LANG`, così i testi controllati
  dai test sono gli stessi su ogni macchina.
- **Costo.**
  - In italiano `tr` ritorna subito.
  - Nelle altre lingue: una ricerca in tabella per i testi fissi, e una
    memoria per thread (2 048 voci, svuotata quando si riempie) per i
    modelli e i testi senza traduzione.
  - I testi oltre i 400 caratteri, che sono contenuto e non etichette,
    non si cercano.
- **Correzione dei dati.** `en.yaml` aveva «Undo» al posto di «Cancel» in
  tre chiavi, «Lines» al posto di «Rows» e un tooltip vuoto. Corretti
  confrontando con `i18n/en.json` di NotePadPQ 2.3.2.

## Conseguenze

- Si ottiene tutta l'interfaccia in inglese senza toccare i punti di
  chiamata: Preferenze, pannelli, dialoghi, barra di stato, orologio.
  - de, es, fr e pl hanno da upstream i testi comuni; i testi solo
    OxiPad appaiono in inglese.
  - ru, zh e hi seguono la stessa regola, con le loro tabelle per menu e
    tooltip.
- I testi nuovi in italiano vanno aggiunti a `ui.en.yaml`.
  `tools/i18n_check.py` elenca quelli che sembrano testo per l'utente e
  non hanno una voce; con `--strict` esce con errore.
- Resta da fare:
  - `ui.de.yaml`, `ui.es.yaml`, `ui.fr.yaml` e `ui.pl.yaml`: stesso
    formato, la riserva inglese resta;
  - le voci delle `pick_list` con tipi propri, il cui `Display` non passa
    da `tr`.
- **Rischio accettato:** un testo dell'utente identico a un'etichetta
  (un file chiamato «Annulla») viene tradotto quando è mostrato.
  L'editor non è toccato, perché disegna su canvas, non con `text()`.

## Verifica

- **Test in `i18n.rs`:**
  - `interface_texts_follow_the_language`: italiano identico; inglese
    con testi esatti, modelli e valori annidati; tedesco con le chiavi di
    upstream e riserva inglese; «Annulla» → «Cancel».
  - `ui_table_keeps_every_placeholder`: ogni voce di `ui.en.yaml`
    conserva i segnaposto.
  - `templates_split_on_their_literals`.
  - `translation_is_cheap`: 10 000 traduzioni miste in 0,77 ms, contro
    25,7 ms senza memoria; soglia del test 20 ms.
- **Xvfb, con `i18n/language = "en"`:** Preferenze, Trova/Sostituisci,
  Decifra, barra di stato e orologio in inglese. Con `"de"`: menu,
  schede e pulsanti in tedesco, testi solo OxiPad in inglese.
- **Suite complete:** 1 004 test verdi in locale e sul 134.

## Aggiornamento 2026-12-14: tabelle de/es/fr/pl

- **Tabelle per lingua:** `ui.de.yaml`, `ui.es.yaml`, `ui.fr.yaml` e
  `ui.pl.yaml` hanno le stesse chiavi di `ui.en.yaml` (il test lo
  verifica, insieme ai segnaposto). In più hanno i testi che le tabelle
  di upstream lasciano in inglese, o in italiano, in quella lingua.
- **Ordine delle fonti** per una lingua diversa da it/en:
  1. traduzioni vere di upstream;
  2. tabella OxiPad della lingua;
  3. `ui.en.yaml`;
  4. voci di upstream identiche all'inglese.

  Una voce di upstream che coincide con il valore inglese della stessa
  chiave non conta come traduzione.
- **Più chiavi per lo stesso testo italiano:** vince la chiave tradotta
  davvero. Per i menu (`label_map`) si guardano prima le chiavi `menu.` e
  `action.`. Prima vinceva la prima chiave in ordine lessicale: il menu
  francese diceva «Text» perché `find_result_panel.col_text` era rimasta
  in inglese.
- **ru/zh/hi:** restano con i testi di upstream e `ui.en.yaml` di riserva.
- **Test:** `interface_texts_follow_the_language` copre de/es/fr/pl/ru.
  `menu_titles_prefer_translated_keys` verifica che «Testo» dia «Texte»
  in francese e «Text» in inglese.

## Come si annulla

Basta far tornare `text` e `text_input` agli import di iced e togliere le
chiamate a `tr` dalle etichette: la vista torna italiana.
`ui.en.yaml` resta come dato, e il costo è minimo.
