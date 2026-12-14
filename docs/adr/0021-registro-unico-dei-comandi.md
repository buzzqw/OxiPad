# ADR 0021 — Registro unico dei comandi

- **Stato:** accettato
- **Data:** 2026-12-14
- **Voce del piano:** A-05

## Contesto

I comandi comparivano in cinque superfici: menu, barra principale, barra
LaTeX/Markdown, menu contestuali e palette, più il dispatcher delle
scorciatoie. Menu, palette e scorciatoie nascevano già dall'albero di
`menu::commands`. Le altre superfici avevano dati propri:

- **Barra principale:** `ToolItem` scriveva a mano il suggerimento con la
  scorciatoia dentro («Salva (Ctrl+S)»). Una scorciatoia cambiata
  dall'utente non si vedeva lì. Il pulsante restava attivo anche quando la
  voce di menu era disabilitata, per esempio «Salva» senza documenti.
- **Menu contestuali:** non mostravano scorciatoie.
- **Palette:** toglieva i doppioni con una ricerca lineare
  (`Vec::contains` su circa 700 voci).
- **Costo:** la barra principale ricostruiva il catalogo a ogni ridisegno,
  0,67 ms. In iced ogni messaggio, compreso il passaggio del mouse, porta
  un `view`.
- **Lingua:** il catalogo cercava le chiavi upstream sui percorsi
  tradotti. In inglese le chiavi salvate nelle impostazioni (per esempio
  un pulsante «Attività progetto») non si trovavano più, e il pulsante
  spariva dalla barra.

## Decisione

Il nuovo modulo `crates/oxi-desktop/src/registry.rs` è l'unica fonte.
`Registry::new(menus, italian)` indicizza per azione le foglie dei menu
tradotti. Per ogni comando tiene percorso, etichetta, scorciatoia
effettiva (override compresi), icona (`icons::for_action`) e stato
abilitato. Per un'azione in più voci vale la prima in ordine di menu.

Il registro non è un secondo elenco da tenere allineato, ma un indice
dell'albero dei menu. Un comando nuovo entra nel registro quando entra in
un menu, anche nascosto (`HIDDEN`).

Le superfici leggono tutte dal registro:

- **Barra principale:**
  - catalogo, etichette e suggerimenti vengono da `registry.toolbar()`;
  - il pulsante di un comando disabilitato è spento e non risponde, come
    le `QAction` condivise di NotePadPQ;
  - `ToolItem` perde il campo `tip`.
- **Barra LaTeX/Markdown:** il suggerimento proprio, tradotto, riceve la
  scorciatoia effettiva (`with_shortcut`).
- **Menu a comparsa:** `open_context_popup` chiama
  `registry.decorate`, così «Taglia», «Copia», «Incolla» e «Seleziona
  tutto» mostrano le scorciatoie del menu principale.
- **Palette:** elenco dal registro, senza doppioni per costruzione, con
  l'icona del comando su ogni riga.
- **Dialogo «Personalizza barra»:** usa lo stesso catalogo.

**Chiavi della barra:** vengono dai menu non tradotti (`italian`), quindi
sono uguali in ogni lingua. Etichette e suggerimenti vengono dai menu
tradotti.

**Cache:** `commands()` si ricostruisce solo quando cambiano il contesto
dei menu (`menu::Context`, ora `PartialEq`) o la lingua, non più a ogni
ciclo di update. Il registro è legato alla stessa `Arc`. `menu::commands`
dipende solo dal contesto, quindi la cache è esatta.

## Alternative considerate

- **Tabella statica di comandi** (id, etichetta, icona, scorciatoia) da
  cui generare i menu. Sarebbe la forma «da manuale» del piano, ma
  vorrebbe dire riscrivere le 4 000 righe di `menu.rs`. Molte voci
  dipendono dal contesto: file recenti, profili, schede, plugin,
  spunte. AGENTS.md chiede di non riscrivere codice che funziona.
  L'indice ottiene lo stesso effetto (una fonte, viste derivate) senza
  toccare la costruzione dei menu.
- **Chiave hash su `Action`**: `Action` porta percorsi e valori e ha solo
  `PartialEq`. La chiave è `format!("{action:?}")`, calcolata solo quando
  il registro si ricostruisce.

## Conseguenze

- **Prestazioni:**
  - Con contesto invariato, `state.registry()` costa 40 µs per ciclo,
    quasi tutto `menu_context()`. Prima: 0,67 ms per il catalogo a ogni
    ridisegno, più `menu::commands` (0,16 ms) e la traduzione a ogni
    ciclo.
  - La ricostruzione completa del registro costa 0,85 ms e avviene solo
    quando i menu cambiano davvero.
- **Esc catturato:** trovato durante il collaudo a vista, era più vecchio
  di questo lavoro. `keyboard::listen` di iced riceve solo i tasti non
  catturati, e un campo di testo con il fuoco cattura Esc. Palette,
  «Vai alla riga» e i dialoghi con un campo chiedevano quindi due Esc. Ora
  `listen_raw` inoltra l'Esc catturato come `Msg::EscapeCaptured`, che
  vale solo con palette, «Vai a…» o un dialogo modale aperti. Nell'editor
  un widget che cattura Esc, come il modo Vim, lo tiene per sé.
- **Cosa resta fuori:**
  - **Annulla e Ripeti** restano sempre attivi con un documento aperto,
    come nel menu: renderli attivi secondo la cronologia sarebbe un
    comportamento nuovo, non verificato su upstream.
  - **Barra LaTeX/Markdown:** i comandi propri (`Action::Bar`) non stanno
    nei menu, e quindi nemmeno nel registro.

## Verifica

- **Test in `registry.rs`:**
  - `toolbars_and_context_menus_only_use_registered_commands`: ogni
    azione di barra principale, barre LaTeX/Markdown e menu contestuale è
    un comando del registro;
  - `toolbar_tooltips_follow_the_user_shortcut`;
  - `context_menus_show_the_main_menu_shortcuts`;
  - `commands_without_a_document_are_disabled_everywhere`;
  - `toolbar_keys_do_not_depend_on_the_language`: fallisce prima della
    correzione.
- **Test `visual_tests::escape_closes_the_command_palette`:** Esc normale
  ed Esc catturato.
- **Xvfb in francese:**
  - suggerimento «Enregistrer (Ctrl+S)»;
  - palette con le icone;
  - menu contestuale con Ctrl+X/C/V/A;
  - un solo Esc chiude palette e «Aller à la ligne».
- **Suite completa in locale:** clippy pulito.

## Come si annulla

`git revert` del commit. Il registro è un indice: togliendolo, le
superfici tornano ai dati propri di prima.
