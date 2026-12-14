# OxiPad ↔ NotePadPQ: analisi delle mancanze e piano per la parità

Data: 2026-12-12 · analisi su OxiPad `5c4e836` · NotePadPQ **2.3.2** (`/home/andres/Progetti/NotePadPQ`; rispetto alla 2.3.1 analizzata cambia solo il numero di versione)

Obiettivo: OxiPad deve sostituire NotePadPQ **funzione per funzione e a vista**, senza perdere le prestazioni e le garanzie di Rust.

> **Obiettivo vincolante (ADR-0015, 2026-12-12, ribadito il 2026-12-13):** non basta la parità: OxiPad deve diventare almeno un valido sostituto di NotePadPQ e degli editor affermati, ed essere **migliore** per efficienza, funzioni e grafica, con particolare attenzione a LaTeX e a CPU/RAM. OxiPad deve essere **almeno equivalente e idempotente** nelle funzioni, **almeno equivalente** nella grafica e **migliore** in CPU/RAM e latenza; ogni punto chiuso richiede test di comportamento, verifica visiva quando conta e, sul percorso caldo, numeri prima/dopo. Il LaTeX è la priorità quando una scelta è ambigua.

## Avanzamento

Aggiornato a ogni punto risolto. ✅ risolto con test · 🟡 parziale · il resto è da fare.

**Decisioni prese da te (2026-12-12):** bersaglio 2.3.2; l'editor Rich Text non serve (P-13 e DEC-2 chiusi: fuori ambito); plugin per ultimi, organizzati come è più efficiente.

| Data | Punto | Esito | Prova |
|---|---|---|---|
| 2026-12-12 | A-02 (avvio): collaudo a vista con `iced_test` (MIT) | 🟡 | `crates/oxi-desktop/src/visual_tests.rs`: la finestra viene disposta davvero e si controlla cosa è visibile |
| 2026-12-12 | X-1 prima voce dei menu coperta | ✅ | `menubar_tooltip_is_suppressed_while_a_menu_is_open` |
| 2026-12-12 | X-2 Esc e dialoghi impilati | ✅ | `escape_closes_print_and_page_setup`, `shortcuts_are_blocked_while_a_dialog_is_open`. La pila di modali vera resta in A-03 |
| 2026-12-12 | X-3 menu della scheda invisibile | ✅ | `tab_context_menu_is_fully_visible`; ora si apre dove si clicca |
| 2026-12-12 | X-4 segnaposto nell'anteprima `.tex` | ✅ | `latex_preview_without_pdf_shows_the_structure` |
| 2026-12-12 | X-5 testo falso del plugin Git | ✅ | testo corretto; commit/push restano in P-08 |
| 2026-12-12 | G-01 icone | ✅ | SVG lucide colorati dal tema, una sola funzione `Action → icona` (`icons.rs`); verificato a video |
| 2026-12-12 | G-02 menu | 🟡 | Etichette, ordine, separatori e sottomenu di NotePadPQ; extra di OxiPad in coda a ogni menu; «Compila/Esegui»; Ctrl+F = Ricerca rapida. Test `menu_icons_match_notepadpq`: restano solo le voci non ancora realizzate (elenco `NOT_YET`) e i plugin |
| 2026-12-12 | G-05 barra LaTeX | ✅ | Pulsanti, ordine, icone e comportamento di upstream (`toolbars.rs`, `langbar.rs`, `bar_dialogs.rs`): sezione/dimensione con valore corrente, ambienti, label/ref/cite/bibliography con richiesta, dialogo immagine (+`graphicx`), «Tabella rapida» completa, righe/colonne ±, Compila/Esegui/Interrompi. Codice di tabella e immagine confrontato con i dialoghi veri (`tools/npq_dialog_oracle.py`, 15 casi) |
| 2026-12-12 | G-06 barra Markdown | ✅ | Tutti i pulsanti con le icone e il comportamento di upstream (titoli, liste, link Ctrl+Shift+K, immagine, griglia tabella, Mermaid + validazione, TOC, wikilink, backlink, allineamenti, export). «Esporta come PDF» ora impagina il Markdown reso — titoli, enfasi, elenchi, tabelle con bordi, codice, citazioni, righe — in testo vettoriale/selezionabile con carta e margini di «Imposta pagina» (`oxi-pdf/src/rich.rs`). **Le immagini locali sono incorporate** (PNG/JPEG, percorso relativo al documento); `pdfimages` lo verifica. Test `rich_pdf_is_a_valid_document`, `long_content_paginates`, `markdown_export_pdf_keeps_headings_lists_and_tables`, `embeds_images_resolved_from_the_base_directory`, `markdown_pdf_embeds_images_from_the_document_directory` |
| 2026-12-12 | G-08 menu contestuali | ✅ | Menu contestuali di editor e schede resi come i menu (stesso componente, mouse e frecce); «Converti in tabella» (Markdown/LaTeX, con o senza intestazione: 11 casi confrontati con upstream), «Lingua dizionario», «Chiedi all'AI» (7 voci), «Cerca su…» (6 motori), texdoc/CTAN e «Vai alla definizione», wikilink, LanguageTool; stessa resa anche per i menu di albero file, struttura, progetto, Git e LSP (`panel_popups_are_menus`). Differenze dichiarate: Wikipedia e le risposte AI escono in una finestra di testo e non in un pannello web (vedi P-*). Dal riferimento vivo (2026-12-12): niente icone nei contestuali, via le voci solo-OxiPad «Segna con colore»/«Rimuovi tutti i mark»/«Fissa nei recenti», etichette allineate. Test `context_menus_match_the_live_reference`, `editor_context_menu_is_a_menu_and_converts_tables` |
| 2026-12-12 | G-09 barra di stato | ✅ | Stessi campi, ordine, testi e separatori (`statusbar.rs`), RAM/CPU di processo e sistema con suggerimento, messaggi che spariscono dopo 4 s; in più l'autore della riga (git blame), se attivo. Test `statusbar::tests`, `status_bar_shows_the_upstream_fields` |
| 2026-12-12 | G-07 barra principale e D-11 «Personalizza» | ✅ | Catalogo di tutte le azioni del programma con le chiavi di NotePadPQ (`customize_toolbar.rs`), due elenchi con ricerca, →/←, doppio clic, trascinamento, Su/Giù/Separatore/Rimuovi, «Ripristina default», OK/Annulla; menu del tasto destro sulla barra con la spunta sulla ricerca rapida. Test `customize_toolbar::tests`, `customize_toolbar_has_the_two_lists`, audit `CustomizeToolbar` |
| 2026-12-12 | G-10 disposizione dei pannelli | 🟡 | Ogni pannello è un dock a sé con titolo e ×: tutti chiusi all'avvio, File/Progetto/Git/Plugin/Cerca a sinistra, Struttura e Include a destra, impilati, larghezze e posizione salvate in sessione; tasto destro sul titolo per cambiare lato. **Aperto**: trascinamento dei dock col mouse, finestre fluttuanti e schede sovrapposte di Qt. Test `docks_start_closed_and_remember_side`, `left_panel_menu_activates_structure_tab` |
| 2026-12-12 | D-01 pannello Cerca/Sostituisci | 🟡 | Il riquadro fluttuante è sostituito dal pannello agganciato a quattro schede (Cerca, Sostituisci, nella directory, nei documenti aperti) con le opzioni dell'originale, elenco delle occorrenze con salto e «Sostituisci» per riga, ricerca intelligente, aggiornamento automatico, directory/filtro/sottodirectory, sostituzione in tutti i documenti aperti. Corretti due errori trovati: «Aa» nella ricerca su disco era invertito e «Sostituisci nei file» interpretava il testo semplice come espressione regolare. **Aperto**: cronologia a tendina nei campi, pannello fluttuante con trasparenza. Test `find_dock_has_the_four_tabs_and_lists_matches`, `directory_search_is_literal_and_case_insensitive_by_default`, `smart_search_wants_every_term_on_the_line` |
| 2026-12-12 | G-03 / E-04 editor | ✅ | Il corpo è in punti come in NotePadPQ (11 pt = 14,7 px, interlinea 19 px), riga del cursore evidenziata e guide di indentazione coi colori del tema; scorrimento e margine di piega c'erano già. **Aggiunte le barre di scorrimento** verticale e orizzontale sempre visibili, con cursore proporzionale, trascinamento e clic sulla traccia; il testo riserva il loro spazio. Corretto un difetto: gli sfondi dei token coprivano riga corrente e guide. Test `indent_guides_follow_the_indentation`, `point_size_drives_pixel_metrics`, `token_background_never_repaints_the_editor_background`, `scrollbars_clamp_to_the_document_and_track_the_longest_line` |
| 2026-12-12 | G-04 schede | ✅ | × dentro la scheda, riordino trascinando (`Command::MoveTab`), tasto centrale per chiudere, percorso in tooltip, «* » per il modificato, scorrimento quando sono troppe, doppio clic sul vuoto per un nuovo documento. Test `move_tab_reorders_without_changing_the_current_one`, `dragging_a_tab_over_another_reorders_them` |
| 2026-12-12 | D-02 Preferenze | 🟡 | OK / Annulla / Applica (Annulla ed Esc ripristinano), gruppo tiling con zona di split, «Clic nel PDF → sorgente», riesecuzione automatica di LaTeX (max 3, anche F-05), terminale scelto da elenco, famiglia di carattere da elenco dei font a spaziatura fissa, Mermaid attivo per impostazione. **Aperto**: finestra ridimensionabile, lingua da tendina. Test `preferences_cancel_restores_and_apply_keeps`, `latex_reruns_only_when_asked_and_needed` |
| 2026-12-12 | D-12 prompt testuali | ✅ | Verificato sul sorgente: per quasi tutti i casi NotePadPQ usa la stessa richiesta a un campo (`QInputDialog`), quindi non è una mancanza. Font, terminale e riesecuzione sono passati a elenchi nelle Preferenze, l'editor a colonne ha il suo dialogo. I campi che upstream legge con `getInt` (rimuovi ogni N-esima, macro N volte, obiettivo di scrittura, larghezza rientro, a capo, zoom) hanno ora la casella numerica con passi −/+, filtro sulle cifre e, per lo zoom, decimali e `%` |
| 2026-12-12 | D-10 editor a colonne | ✅ | Dialogo come `ui/column_editor.py` (Numeri/Testo, inizio, incremento, formato, padding, prefisso, suffisso, anteprima di 5 righe), inserimento alla colonna di inizio della selezione. Test `column_dialog::tests`, `column_editor_dialog_shows_every_control` |
| 2026-12-12 | D-03 revisione ortografica | ✅ | Dialogo come `ui/spell_check_dialog.py` (lingua, parola, contesto, suggerimenti, Ignora, Ignora tutto, Sostituisci, Sostituisci tutto, Aggiungi al dizionario, errori rimanenti). Differenza voluta: «Aggiungi al dizionario» salva davvero (upstream lì solo per la sessione). Niente più finestra di riepilogo dopo F4. Test `spell::tests`, `spell_review_dialog_shows_every_control`, audit dei menu |
| 2026-12-12 | E-06 ortografia e LaTeX | ✅ | `spell::words` riporta `iter_spell_words` in Rust: comandi, argomenti di chiave/percorso/colore, matematica, ambienti opachi, commenti, URL, percorsi, elisioni e accenti TeX. Confronto con l'originale su 16 casi (`tools/npq_spell_oracle.py`, `words_match_notepadpq`). Resta `hunspell` esterno |
| 2026-12-12 | D-07 impostazioni pagina | ✅ | Formato (anche personalizzato), orientamento, unità mm/pollici/punti, margini con decimali, pagine per foglio e ordine (passati a CUPS), miniatura del foglio. Test `units_convert_margins_and_custom_paper`, `print_dialogs_show_every_control` |
| 2026-12-12 | D-08 stampa | ✅ | Opzioni come `ui/print_options_dialog.py` (4 preset, intestazione e piè a tre campi, linee, carattere, segnaposto), poi stampante, copie e intervallo; invio con `lp`. Corpo nel font dell'editor |
| 2026-12-12 | D-09 anteprima di stampa e PDF | ✅ | Anteprima in finestra navigabile (pagine, zoom, Stampa) invece che nel pannello. «Genera PDF» resta testo semplice, come upstream (`setPlainText`: la riga «syntax highlighting» di D-09 era un errore di analisi), e ora apre il file generato |
| 2026-12-12 | Difetto: chiavi fuori schema | ✅ | Una chiave non registrata in `oxi-config` non si salvava, senza errori: riesecuzione automatica, sincronizzazione inversa, percentuale dei bordi (D-02) e unità, margini decimali, pagine per foglio e ordine (D-07) si perdevano al riavvio. Registrate; il test `every_written_key_is_in_the_schema` lo impedisce |
| 2026-12-12 | E-01 evidenziazione automatica | ✅ | Parola sotto il cursore (intera, maiuscole distinte, non sul bordo né con selezione, fino a 200 kB), voce in Cerca con la preferenza `editor/smart_highlight_enabled`. Test `word_under_cursor_highlights_whole_occurrences_only` |
| 2026-12-12 | Menu allungati da voci in più (segnalazione) | ✅ | Le aggiunte di OxiPad ripetevano voci e allungavano i menu (Visualizza: 7 in più, con due sottomenu doppioni). La barra ora non aggiunge voci a Modifica, Cerca e Visualizza (test `the_bar_adds_nothing_to_notepadpq`); gli altri comandi solo di OxiPad restano nella palette e con le scorciatoie. DEC-7 rivista: gli extra non stanno nei menu. Restano in più: «Profilo attivo» (fino a F-05), «Pannello Git» nel sottomenu Git, i sottomenu dei plugin (fase P) |
| 2026-12-12 | F-06 ricerca incrementale | ✅ | Barra come `ui/incremental_search.py` (conteggio, Aa, `.*`, `\b`, ▲ ▼ ✕, F3/Shift+F3/Esc), prima voce di Cerca, Ctrl+Shift+F2. Differenza voluta: modificando il documento si aggiornano le evidenziazioni senza spostare il cursore (upstream salta all'occorrenza). Test `options_change_what_matches`, `incremental_search_bar_finds_while_typing` |
| 2026-12-12 | F-02 lista delle funzioni | ✅ | Filtro, ordine A-Z/per riga, aggiorna, numero di riga, gruppi per tipo o albero per livelli, conteggio. I 22 preset sono quelli di NotePadPQ (stesso autore; il file là è EUPL, qui entra sotto Apache-2.0: da confermare). Test `outline::tests`, `every_upstream_preset_compiles`, `function_list_has_filter_sort_and_line_numbers` |
| 2026-12-12 | F-03 lista degli include | ✅ | Come `ui/include_list.py`: stato ✓/⚠/?, gruppi per comando, immagini e link Markdown, cartella di confronto per documento con i file non inclusi e il loro inserimento, filtro, riepilogo, anteprima immagine nel suggerimento. Test `include_list::tests`, `include_list_shows_state_and_offers_the_unused_files` |
| 2026-12-12 | E-05 rinomina ambienti | ✅ | Lasciando il nome modificato di `\begin{…}` o `\end{…}`, l'altro capo (trovato per annidamento) lo segue; cursore invariato. Test `env_rename::tests`, `renaming_an_environment_updates_its_other_end` |
| 2026-12-12 | E-10 istanza singola | ✅ | Come `core/single_instance.py`: un secondo avvio passa i file alla finestra aperta (socket locale con conferma), che li apre in schede e torna in primo piano. Il socket è distinto per cartella di configurazione ed eseguibile, così versioni diverse non si intercettano. Solo Unix. Test `a_second_start_hands_its_files_to_the_first` e prova con due avvii |
| 2026-12-12 | E-11 immagini trascinate | ✅ | In LaTeX si apre l'assistente figura col file già scelto; in Markdown l'immagine è copiata in `assets/` e collegata. Gli altri file si aprono. Test `dropped_images_are_inserted_not_opened` (il trascinamento dal desktop va provato a mano) |
| 2026-12-12 | F-07 file browser | ✅ | Come `ui/file_browser.py`: percorso, Home, scegli cartella, su, segui il file attivo, colonna «Nome» ordinabile, file nascosti visibili, doppio clic per aprire, menu contestuale upstream. **Corretto un difetto grave**: «Elimina» cancellava subito e per sempre, anche cartelle; ora chiede conferma e sposta nel cestino (crate `trash`). Senza watcher: l'albero si rilegge ogni 2 s. Test `file_browser_asks_before_deleting` |
| 2026-12-12 | F-08 gestione progetti | ✅ | Come `ui/project_manager.py`: Nuovo, Apri, Salva, +File, +Gruppo, Rimuovi, file `.npqproj` intercambiabile con NotePadPQ (percorsi relativi), conferma delle modifiche non salvate, rinomina gruppo, menu contestuale. Il formato upstream ha gruppi piatti: la voce «gruppi annidati» di questo documento era sbagliata. Test `npqproj_stores_relative_paths_and_reads_them_back`, `project_manager_groups_files_and_saves_them` |
| 2026-12-12 | F-10 struttura JSON/XML | ✅ | Come `ui/json_xml_panel.py` (Ctrl+Shift+J): albero a righe virtuali, filtro, espandi/comprimi, Formatta, modifica dei valori col doppio clic, salto nel testo e selezione dal cursore. Differenza voluta: in XML si sostituisce solo il valore toccato (upstream riscrive il file e perde i commenti). **Corretto un difetto**: «Formatta documento» riordinava le chiavi JSON in ordine alfabetico. Test `json_xml::tests`, `keys_keep_their_order`, `json_panel_edits_the_document` |
| 2026-12-12 | F-11 cronologia locale | ✅ | Come `ui/local_history_dialog.py`: con l'autobackup attivo ogni salvataggio (e il backup periodico) lascia uno snapshot datato; elenco, anteprima, ripristino con conferma (il contenuto corrente diventa a sua volta uno snapshot). Nomi e limiti (20 per file, 200 totali) come upstream. Test `snapshots_are_dated_deduplicated_and_pruned`, `local_history_lists_and_restores_saved_versions` |
| 2026-12-12 | F-09 Esporta come | ✅ | Come upstream: DOCX, ODT, HTML e LaTeX; con pandoc (titoli, elenchi e tabelle restano), in un altro thread con «Annulla» e limite di 30 s; avviso prima di convertire testo senza struttura. **Senza pandoc** il Markdown viene convertito in Rust puro (`oxi-build/src/markdown_doc.rs`): DOCX OOXML, ODT e frammento LaTeX costruiti dall'AST di `pulldown-cmark` con titoli, enfasi, codice, citazioni, elenchi annidati e tabelle; gli altri formati di ingresso restano un errore chiaro. Nel ripiego senza pandoc le immagini diventano testo alternativo (`[immagine: alt]`); con pandoc vengono incorporate. Differenza voluta: l'HTML di un sorgente non Markdown resta testo preformattato. Test `export_writes_each_format`, `export_of_plain_text_asks_before_converting`, `docx_contains_structure_styles_and_tables`, `odt_round_trips_through_the_odf_reader`, `latex_escapes_and_maps_structure` |
| 2026-12-12 | E-02 selezione rettangolare | ✅ | Come Scintilla in upstream: Alt+trascina e Alt+Shift+frecce, senza spazio virtuale (upstream non lo attiva); si scrive su tutte le righe, copia/taglia il blocco, incolla in colonna. Test `alt_drag_selects_a_rectangle_and_types_on_every_line`, `rectangle_cut_and_column_paste`, `alt_shift_arrows_extend_the_rectangle` |
| 2026-12-12 | A-01 riferimento vivo | ✅ | `tools/npq_export.py` esporta in un sol avvio menu (`npq_menu.tsv`, 542 voci), barre (`npq_toolbars.tsv`, 154 voci) e menu contestuali (`npq_context.tsv`, 91 voci). I test `menu_icons_match_notepadpq`, `toolbars_match_the_live_reference` e `context_menus_match_the_live_reference` confrontano il modello vero con la fixture: una divergenza è un test rosso, non un'opinione |
| 2026-12-12 | Vista divisa che si apriva da sola | ✅ | La striscia del bordo superiore copre la barra delle schede: un semplice clic su una scheda impostava il bordo e al rilascio apriva lo split. Ora serve un trascinamento oltre 6 px (`TabDrag::moved`) **e** le zone di drop partono sotto la striscia delle schede (`toolbars::editor_top`): prima qualunque trascinamento di tab cadeva nella striscia superiore e apriva lo split invece di riordinare. Chiusa anche la chiusura che lasciava `split_open` acceso. Test `clicking_a_tab_does_not_open_the_split_view`, `split_drop_zones_start_below_the_tab_strip` |
| 2026-12-12 | G-08 contestuali pari a upstream | ✅ | Dal riferimento vivo: nessuna icona nei menu contestuali e nei popup delle barre (solo la menubar le ha), via le voci solo-OxiPad «Segna con colore» e «Rimuovi tutti i mark» (restano in palette e nel menu Cerca), etichette allineate («Chiudi tutto», «Copia percorso file», «Apri directory contenente»), via «Fissa nei recenti» non presente upstream. Test `context_menus_match_the_live_reference` |
| 2026-12-12 | Barra LaTeX: etichetta Cita/Bib | ✅ | Il pulsante mostra «Cita / Bib», la traduzione italiana che NotePadPQ usa davvero (il testo fisso inglese era lo scostamento). Verificato da `toolbars_match_the_live_reference` |
| 2026-12-12 | Difetto: dialoghi dei menu poco visibili | ✅ | I prompt e i chooser erano pannelli con bordo da 1 px senza intestazione, centrati dentro l'area sbagliata. Ora tutti i modali usano `modal_layer`: sfondo attenuato, bordo da 2 px con raggio 10, titolo con × e separatore, centratura sulla finestra (`PROMPT_W`). Test `prompt_dialog_is_centered_in_the_window` |
| 2026-12-12 | Difetto: esportazione in parallelo | ✅ | Il file temporaneo per pandoc aveva nome fisso per processo: due conversioni nello stesso processo si cancellavano il file (test ODT instabile). Ora nome unico per chiamata. Test `export_writes_each_format` stabile |
| 2026-12-12 | F-09 senza pandoc (ripiego Rust) | ✅ | `oxi-build/src/markdown_doc.rs`: DOCX (OOXML con stili, numerazione, tabelle), ODT e frammento LaTeX dall'AST di `pulldown-cmark`; elenchi annidati, codice, citazioni e tabelle. Test `docx_contains_structure_styles_and_tables`, `odt_round_trips_through_the_odf_reader`, `latex_escapes_and_maps_structure` |
| 2026-12-12 | G-06 «Esporta come PDF» impaginato | ✅ | `oxi-pdf/src/rich.rs` dispone i blocchi Markdown con krilla: titoli, enfasi, elenchi con rientro, tabelle con bordi e intestazione ripetuta a pagina nuova, codice su sfondo, citazioni e righe; testo vettoriale selezionabile, carta/margini di «Imposta pagina». Test `rich_pdf_is_a_valid_document`, `long_content_paginates`, `markdown_export_pdf_keeps_headings_lists_and_tables` |
| 2026-12-12 | P-02 formatter nel menu Strumenti | ✅ | «Format Document» (Ctrl+Alt+Shift+D), «Format Selection» (Ctrl+Alt+Shift+S) e «Preferenze Formatter…» con le icone di upstream (`sparkles`, `file-check`, `settings`); usano il comando configurato per linguaggio, la formattazione nativa JSON/XML e il format-on-save. Il documento intero viene selezionato prima della sostituzione, la selezione è obbligatoria per «Format Selection». Test `every_menu_item_works`, `menu_icons_match_notepadpq` |
| 2026-12-12 | P-03 Cifra/Decifra nel menu Strumenti | 🟡 | Sottomenu «Cifra/Decifra» con «Cifra testo selezionato…» (Ctrl+Shift+E) e «Decifra testo selezionato…» (Ctrl+Shift+W), icone `lock`/`keyboard`; dialogo con algoritmo, password (mostra/nascondi), formati legacy e shift Cesare; selezione o intero documento, annullabile. Formati: AES-256-GCM, ChaCha20-Poly1305, legacy GCM/ChaCha, XOR e Cesare, byte-compatibili con NotePadPQ (`oxi-crypto`); la compatibilità è verificata contro vettori deterministici generati dalla vera `cryptography` Python (`fixtures/ui/npq_crypto_vectors.json`, `tools/npq_crypto_vectors.py`). Le scorciatoie doppie si risolvono sul contesto: con una selezione attiva vince cifra/decifra (DEC-4). **Aperto**: i legacy AES-CBC/128-CBC, 3DES-CBC e DES-CBC non hanno ancora un lettore Rust. Test `crypto_dialog_round_trips_the_whole_document`, `every_menu_item_works`, `menu_icons_match_notepadpq` |
| 2026-12-12 | E-07 tooltip dei comandi LaTeX | ✅ | Al passaggio del mouse su un comando in modalità LaTeX compare la scheda di NotePadPQ: firma, descrizione, pacchetto ed esempio. I 339 comandi sono estratti dal sorgente upstream in `fixtures/ui/npq_latex_tooltips.json` da `tools/npq_latex_tooltips.py` (stessa riserva di licenza EUPL dei preset, da chiarire); `latex_tooltips::command_at` riconosce nome e barra rovesciata, ignora `\\`. Il riquadro si ancora al puntatore, resta nella finestra e sparisce con menu/dialoghi. Test `finds_the_command_under_the_pointer`, `fixture_has_every_upstream_command` (339), `hover_on_a_latex_command_shows_the_upstream_tooltip` |
| 2026-12-12 | Grafica: scrollbar, barra di stato, orologio | ✅ | Confronto reale affiancato sotto Xvfb (immagine in §5): barre di scorrimento verticale/orizzontale nell'editor (prima assenti), separatori della barra di stato **prima troppo scuri** (`c.border`, quasi invisibili) ora `c.text_dim` e verificati a pixel, giorno dell'orologio con l'iniziale maiuscola come `QLocale`, finestra predefinita 1200×750 come upstream. Resta il cursore delle scrollbar senza le frecce di Qt. Test `scrollbars_clamp_to_the_document_and_track_the_longest_line`, `status_bar_shows_the_upstream_fields`, `clock_has_date_day_and_time` |
| 2026-12-12 | E-08 Aiuto contestuale F1 | ✅ | F1 apre un dialogo che indicizza il manuale (`docs/manuali/MANUAL_EN.md`, incorporato): titoli di sezione e, per una ricerca non vuota, il testo in grassetto. La query iniziale è la selezione o la parola sotto il cursore; Invio apre la prima voce, il clic una qualsiasi, e il manuale si apre alla riga. F1 non è più l'hover LSP (resta nel menu Compila/Esegui senza scorciatoia). Icona `help-circle`. Test `context_help_searches_the_manual_and_opens_a_section`, `every_menu_item_works`, `menu_icons_match_notepadpq` |
| 2026-12-12 | P-08 Git: commit, push, pull, stash | 🟡 | Pannello Git con menu «Azioni ▾»: prepara tutto (`add -A`), commit con messaggio, push, pull, fetch `--prune`, stash `-u` e ripristino; restano stage/unstage per file, branche e refresh. Il plugin non dice più «sola lettura» e rimanda alle azioni del pannello. Test `stages_and_commits_in_a_temporary_repository` | **Aperto**: scelta dei file nel commit, diff colorato, log, scarto, credenziali, URL remoto, SVN (P-08) |
| 2026-12-12 | F-05 schede del pannello Build | 🟡 | Il pannello ha ora le schede interne **Log / Errori / Diagnostica / Task** come upstream: Errori elenca i diagnostici del log (clic e «Correggi»), Diagnostica i marcatori inline dell'editor con riga/colonna e salto, Task le attività `tasks.json`/progetto con comando ed esecuzione tramite il meccanismo esistente. Test `build_panel_switches_between_log_errors_diagnostics_and_tasks` | **Aperto**: comando personalizzato con Esegui/Stop/PTY/riavvio e stdin dal pannello, Override del profilo, «Analizza log con AI» (F-05) |
| 2026-12-12 | P-11 Visualizzatore PDF | 🟡 | «Plugin › Visualizzatore PDF › Apri PDF…» apre un visualizzatore con rendering reale (hayro), pagina precedente/successiva, zoom −/+ e percentuale, file e pagina nell'intestazione; Esc/× chiudono. Differenza dichiarata: finestra modale invece di una scheda come upstream (P-11). Test `pdf_viewer_opens_navigates_and_closes`, `every_menu_item_works`, `menu_icons_match_notepadpq` |
| 2026-12-12 | Menu Plugin: nomi e icone di upstream | ✅ | Rinominati i plugin come NotePadPQ («AI Assistant», «Confronta e unisci…», «Navigatore FTP/SFTP/SMB», «Visualizzatore Hex», «LanguageTool locale», «Cerca PQ», «Foglio di calcolo», «Ricerca Web», «REST Client») e aggiunta l'icona `clipboard` a «Cronologia appunti». `NOT_YET` scende a due voci: Rich Text (fuori ambito) e About Qt (non applicabile). Restano le voci dei sottomenu dei plugin non ancora realizzate (connessioni DB, impostazioni LanguageTool, «Apri foglio…», Web Search). Test `menu_icons_match_notepadpq`, `every_menu_item_works` |
| 2026-12-12 | LanguageTool e Foglio di calcolo nel menu | ✅ | «LanguageTool locale» ha «Attiva controllo LanguageTool» (impostazione), «Controlla documento corrente» (plugin) e «Impostazioni...» (dialogo); il sottomenu resta senza icona come upstream. «Foglio di calcolo › Apri foglio…» apre CSV/TSV/Excel/ODS. Il dialogo del foglio ora passa dal meccanismo testabile (`cfg(test)`), prima apriva un dialogo reale anche nei test. Test `every_menu_item_works`, `menu_icons_match_notepadpq` |
| 2026-12-12 | Verifica esterna delle esportazioni (LibreOffice/pdftotext) | ✅ | La verifica «chi è chiuso» ha trovato **tre difetti reali** nel writer appena scritto: namespace XML concatenati (`xmlns:text` senza spazio), `w:lvlText` con `\.` letterale nei numeri di elenco DOCX, e ODT senza `table:table-column` (la tabella si apriva a una colonna). Corretti; ora LibreOffice apre DOCX/ODT e conserva titoli, elenchi numerati/puntati, tabelle a più colonne, citazioni e codice; `pdftotext` estrae titoli, elenchi, tabella e coda del PDF. Test `docx_and_odt_are_well_formed_xml` (roxmltree su ogni parte XML) + `tools/export_validate.sh` |
| 2026-12-12 | Prestazioni: tick e risorse | ✅ | Il tick di 2 s ricostruiva l'intera vista: ~2% CPU inattiva e ~0,2 s per ridisegno su 3 MB. Ora il tick è adattivo (20 s per documenti <1 MB, 60 s per i grandi o barra nascosta). Misure sotto Xvfb sullo stesso file: avvio 121 ms contro 640 ms; RSS 63 MB contro 186 MB (piccolo), 124 MB contro 252 MB (`OBSSv2.tex` 3 MB); CPU inattiva 0,37% contro 0,40% (piccolo), 0,00% contro 0,20% (grande). Metodo: `VmRSS` e delta `utime+stime` da `/proc`, 5 avvii per l'avvio |
| 2026-12-12 | G-06 immagini nel PDF Markdown | ✅ | Le immagini da sole in un paragrafo diventano un blocco `Image` nell'AST (quelle in linea restano testo con l'alt) e il PDF le incorpora da PNG/JPEG risolvendo il percorso relativo al documento, scalate alla larghezza utile; documento senza immagine valida → testo alternativo. Difetto latente corretto: l'indice di link/immagini contava caratteri invece di run, quindi alt e URL si attaccavano al testo sbagliato quando i run erano fusi. Verifica esterna con `pdfimages` in `tools/export_validate.sh`. Test `standalone_images_become_blocks_inline_ones_stay_text`, `embeds_images_resolved_from_the_base_directory`, `markdown_pdf_embeds_images_from_the_document_directory` |
| 2026-12-12 | Idempotenza di export e formattazione | ✅ | Scrivere due volte lo stesso Markdown produce DOCX/ODT **byte per byte identici**; formattare due volte lo stesso Rust non cambia più il testo. Test `docx_and_odt_writes_are_deterministic`, `formatter_formats_a_rust_document_with_the_external_tool` (seconda passata) |
| 2026-12-12 | Scrollbar senza costo sul percorso di digitazione | ✅ | La larghezza massima del documento (per il cursore della barra orizzontale) era ricalcolata scandendo tutto il file a ogni revisione, quindi a ogni tasto. Ora è calcolata al caricamento e cresce in modo incrementale col solo testo inserito: nessuna scansione O(file) per tasto o per disegno. Il massimo può restare più largo dopo aver cancellato la riga più lunga, finché il documento non viene ricaricato (innocuo). Test `scrollbars_clamp_to_the_document_and_track_the_longest_line` |
| 2026-12-13 | **Riverifica dei punti chiusi** (confronto affiancato sotto Xvfb con NotePadPQ 2.3.2 dai sorgenti, stessi file) | 🟡 | La riverifica ha trovato difetti dentro punti dati per chiusi; elencati qui sotto, ognuno con il suo test. Le immagini prima/dopo sono nel registro di sessione |
| 2026-12-13 | G-02 riaperto e chiuso: **il test dei menu controllava solo le icone** | ✅ | `menu_icons_match_notepadpq` saltava le voci senza icona e non guardava ordine né scorciatoie, mentre il documento diceva il contrario. Nuovo `menubar_order_and_shortcuts_match_the_live_reference`: ogni menu e sottomenu ha le voci di upstream nello stesso ordine, con le stesse scorciatoie, e le aggiunte di OxiPad solo in coda. Ha trovato **44 scostamenti**, corretti: «Stampa…» e «Anteprima di stampa» invertite; «Evidenziazione automatica parola» nel posto sbagliato; «Modifica tabelle» prima dei riferimenti; «Typst» in mezzo ai tipi di file; menu Plugin in ordine diverso con voci in più davanti; etichette diverse («Declassa» → «Abbassa sezione», «decrescente» → «discendente», «Inserisci colonna a sinistra/destra», «🖊  Multi-cursore»); scorciatoie mancanti Ctrl+0 e Ctrl+Alt+R. Le 13 lacune rimaste (voci dei plugin della fase P, Editor BibTeX P-17, acceleratore C++ non applicabile, Ctrl+Shift+I per DEC-4) sono in `KNOWN_GAPS`, che può solo accorciarsi |
| 2026-12-13 | Scorciatoie doppie di upstream (DEC-4) decise dal contesto | ✅ | In NotePadPQ Ctrl+0 e Ctrl+Alt+R sono su più voci: Qt le rende ambigue e non fanno nulla. In OxiPad Ctrl+0 toglie i marchi se ce ne sono, altrimenti fa lo zoom predefinito; Ctrl+Alt+R in un `.tex` inserisce il riferimento all'etichetta successiva, altrove ruota la vista divisa. Test `ctrl_zero_clears_marks_or_resets_zoom`, `ctrl_alt_r_inserts_the_next_reference_in_latex` |
| 2026-12-13 | G-03 riaperto e chiuso: **corsivo dei commenti mai disegnato** | ✅ | Il tema Dark chiede i commenti in corsivo, ma con la famiglia generica `Monospace` cosmic-text non trova la variante (DejaVu ha solo «Oblique») e li disegnava dritti. Ora il carattere predefinito è il primo installato della lista di upstream (JetBrains Mono, Fira Code, Hack, DejaVu Sans Mono, Liberation Mono, Courier New), cercato una volta nel database già caricato da iced. Test `default_font_is_the_first_installed_upstream_monospace`. Corretta anche l'affermazione «interlinea 19 px come upstream»: NotePadPQ usa 17 px col lexer LaTeX e 24 px col Markdown (il titolo H1 ingrandito alza tutte le righe); OxiPad tiene 19 px costanti, scostamento voluto |
| 2026-12-13 | Colori del Markdown come upstream | ✅ | `**grassetto**` era giallo e dritto, `*corsivo*` viola e dritto, le citazioni tutte verdi. Ora come `config/themes.py` di NotePadPQ: `**` colore «keyword» in grassetto, `*` colore «string» in corsivo in ogni tema, codice «string2», link «string», numeri degli elenchi numerati «number», citazioni colorate solo sul marcatore `>` (il testo citato conserva grassetto, codice e link: prima no). Test `markdown_emphasis_matches_upstream_in_every_theme`, `markdown_quote_colours_only_the_marker_and_keeps_inline_styles`, `markdown_numbered_list_markers_use_the_number_colour` |
| 2026-12-13 | Menu della grandezza di upstream | ✅ | Righe da 25 px, testo da 13 px e menubar da 26 px: il menu Visualizza non entrava nella finestra predefinita 1200×750 e serviva lo scorrimento. Ora come Qt Fusion a 96 dpi: righe 22 px, testo 12 px, menubar 22 px, separatori 3 px; il menu entra intero come in NotePadPQ. Le voci con spunta che hanno un'icona mostrano l'icona, incorniciata quando attiva, invece di una casella (come upstream). Test `keyboard_navigation_scrolls_tall_menus` aggiornato alle nuove misure |
| 2026-12-13 | Barra principale piatta | ✅ | I pulsanti erano riquadri incorniciati con icone da 18 px; upstream ha QToolButton piatti con icone da 20 px. Ora bordo e fondo solo al passaggio del mouse, icone 20 px. La barra del linguaggio resta incorniciata, come upstream |
| 2026-12-13 | G-09 riaperto e chiuso: RAM/CPU dopo 20 s e campi schiacciati | ✅ | RAM e CPU comparivano solo al primo tick, 20 s dopo l'avvio; ora subito, come upstream. I campi vuoti si riducevano a «\| \|»: ora conservano la larghezza come le QLabel di Qt, con 10 px di margine per campo. Misura a vista sullo stesso file: **RAM 25 MB contro 194 MB** di NotePadPQ |
| 2026-12-13 | «LaTeX › Inserisci immagine…» con il dialogo completo | ✅ | La voce di menu inseriva una figura fissa senza chiedere larghezza, didascalia ed etichetta e senza `\usepackage{graphicx}`; upstream apre lo stesso dialogo della barra LaTeX (`_open_image_dialog`). Ora anche OxiPad, e il vecchio percorso è stato tolto. Collaudo `every_menu_item_works` |
| 2026-12-13 | D-02 riaperto e chiuso: **Preferenze senza pulsanti alla misura predefinita** | ✅ | A 1200×750 il corpo della scheda Editor, a `Shrink`, schiacciava a zero la riga in fondo: OK, Annulla e Applica erano pillole vuote; le linguette di larghezza uguale facevano debordare «Completamento». Ora il dialogo ha altezza costante come il QDialog di upstream, scorre solo il corpo, le linguette sono larghe quanto il testo e hanno i nomi di upstream («Autocompletamento», «Compilazione»), con «AI» (aggiunta OxiPad) in coda. Test `preferences_buttons_are_visible_on_every_tab_at_the_default_size` su tutte le 9 schede |
| 2026-12-13 | Ricerca tollerante agli accenti: forme equivalenti non trovate | ✅ | Un test di proprietà ha trovato due casi in cui il testo cercato non trovava sé stesso, ereditati da `core/text_search.py`: «ê+◌̀» (forma parzialmente composta di «ề») e gli ideogrammi di compatibilità che NFC sostituisce (U+2F800 → U+4E3D). Ora la ricerca accetta anche le composizioni intermedie e il testo così come è stato digitato. Test `partially_composed_accents_are_found`; il seme di regressione di proptest è nel repository |
| 2026-12-13 | **Typst: 40 secondi per fotogramma** | ✅ | L'evidenziazione Typst cercava la posizione di ogni nodo ripartendo dalla radice (costo quadratico) e rianalizzava il file a ogni ridisegno: un `.typ` da 265 KB bloccava l'editor per 40 s a fotogramma. Ora le posizioni vengono da `LinkedNode` durante la visita e il risultato resta in cache fino al prossimo edit: **29 ms la prima volta, 5 µs per fotogramma** |
| 2026-12-13 | Lexer LaTeX: costo per tasto indipendente dalla lunghezza | ✅ | Le parentesi colorate rileggevano il file dall'inizio a ogni tasto (7 ms su 3 MB). Ora punti di ripresa ogni 64 KB, e stati del lexer ogni 256 KB che sopravvivono alla potatura; la cache si tronca con `split_off` invece di `retain`. Su `OBSSv2.tex` (3 MB): **tasto in fondo 7,4 → 0,16 ms, a metà 9 → 0,15 ms**, salto fine→metà ~5 → 0,8 ms, metà→fine 0,17 ms. Test `latex_long_jumps_match_a_full_scan` (700 KB, salti e edit, confronto con lettura completa) |
| 2026-12-13 | Markdown: colori sbagliati sotto un blocco di codice nuovo | ✅ | Dopo un edit gli stati «dentro un blocco ```» delle righe sotto non venivano invalidati: aprire un blocco in cima lasciava il resto colorato come testo. Ora si scartano dalla riga modificata in giù. Il salto in fondo a 1,1 MB passa da 20 a 0,9 ms (scansione dei soli delimitatori, punti di ripresa ogni 64 righe). Test `markdown_edits_refresh_the_fence_state_below` |
| 2026-12-13 | Anteprima PDF: niente giro PNG, pagine in parallelo, link dopo | ✅ | Ogni pagina era codificata in PNG (8–12 ms) e decodificata da iced (3,5 ms) dopo un rendering da 9 ms: ora i pixel passano direttamente (`Handle::from_rgba`). Le pagine della finestra continua si disegnano su fino a 4 thread; `lopdf` (83 ms su 1,4 MB, solo per i link) si carica in un thread mentre si disegna e i link arrivano con un messaggio a parte, senza ritardare le pagine. Corretto anche un ordinamento quadratico delle pagine nell'estrazione dei link. Misure su `debian-reference.it.pdf` (291 pagine): **finestra da 5 pagine 94 → 27 ms**, apertura con link in coda 89 → 11 ms |
| 2026-12-13 | **SyncTeX nativo** | ✅ | Ogni salto avviava il programma `synctex`, che rileggeva e decomprimeva l'intero `.synctex.gz`; il salto inverso rileggeva anche tutto il PDF per la dimensione della pagina. Ora `oxi-synctex` legge il file una volta (anche gz) in un indice compatto in cache finché il file non cambia, e la dimensione della pagina viene dal documento già aperto per l'anteprima. Funziona anche senza TeX Live (Tectonic); il programma `synctex` resta come ripiego. Misura su un file da 23 MB (300 pagine, ~900 000 record): lettura 168 ms una volta, poi **~1 µs per salto**, indice da 54 000 punti (<1 MB) |
| 2026-12-13 | SyncTeX nativo **verificato su TeX Live 2026** (pdfLaTeX, XeLaTeX, LuaLaTeX) | ✅ | Documento di prova di 5 pagine con `\input`, equazioni ed elenchi, confrontato riga per riga con `synctex view` (204 righe) e su una griglia di 540 clic con `synctex edit`. I dati reali hanno mostrato due cose che il campione scritto a mano non aveva: ogni riga visiva comincia con un record che porta la riga di *fine* paragrafo, e LuaTeX assegna a crenature e glifi la riga dove è scattata la composizione della pagina. Questi record ora sono «deboli» (usati solo se non c'è altro) e i clic scelgono la riga visiva il cui box contiene il punto. Risultato: **pagina in avanti uguale al CLI in 204/204 righe** con tutti e tre i motori (posizione entro 3 pt nell'85–90%: le differenze sono righe vuote e preambolo); **all'indietro, sul corpo del testo, riga esatta 80–83% ed entro 2 righe 92–98%**. Nei margini OxiPad dà la riga di testo più vicina, mentre il CLI dà la riga dell'interruzione di pagina. Test di confronto `tests/compare_cli.rs` (si esegue sui dati raccolti); test unitari riscritti sul formato reale |
| 2026-12-13 | SyncTeX nativo su **OBSSv2.tex reale** (XeLaTeX, 578 pagine) | ✅ | Compilato su una macchina di prova con TeX Live 2026, in una copia temporanea, con segnaposto per le immagini mancanti. `.synctex.gz` da 5 MB: il CLI `synctex` impiega **276 ms per ogni salto**; OxiPad legge l'intero file **una volta in 220 ms**, poi ogni salto costa microsecondi. Il confronto ha trovato un caso nuovo: il contenuto degli ambienti a più colonne e delle tabelle è attribuito solo alla riga che li chiude, e la ricerca della riga vicina guardava solo i record «forti», quindi finiva 6 pagine più avanti. Ora la ricerca considera tutti i tipi di record. Risultato su 1111 righe campione: **pagina uguale al CLI nel 99%**; le 11 differenze sono risultati del CLI sul numero di pagina o sull'intestazione della pagina precedente (y ≈ 807 o 35), dove OxiPad indica il testo sulla pagina giusta. Sul documento di prova la posizione entro 3 pt sale all'88–92% |
| 2026-12-13 | SyncTeX all'indietro su OBSS (pagine a due colonne, tabelle, pacchetti) | ✅ | Griglia di 2610 clic su 58 pagine confrontata con `synctex edit`. Due difetti trovati e corretti: (1) la riga visiva si sceglieva solo in verticale, quindi nelle pagine `multicols` un clic nella colonna destra poteva finire nella sinistra; ora conta anche l'estensione orizzontale del box; (2) a pagina 1 un clic poteva portare dentro `pgflibraryfadings.code.tex` di TeX Live: i file del progetto (sotto la cartella del `.synctex`) ora hanno la precedenza. Riga esatta come il CLI **da 1426 a 1943 su 2610 (55%→74%)**, entro 2 righe altre 127. Le differenze restanti sono clic su spazi bianchi, celle `\rowcolor` e titoli d'ambiente, dove il CLI stesso salta a righe `\index`/`\medskip`. Documento di prova: 77–78% esatte, invariato. Indice: 109 000 punti, letto in 220–240 ms, ~3 µs per clic contro **276 ms del CLI** |
| 2026-12-13 | Anteprima PDF su OBSS reale (578 pagine, 3,9 MB) | ✅ | Apertura 19 ms; finestra continua di 5 pagine a 150%: 27–36 ms (60 ms la prima, che decodifica i font); link pronti in sottofondo ~130 ms dopo l'apertura, senza ritardare le pagine. Immagini sostituite da segnaposto: con le figure vere il rendering costerà di più |
| 2026-12-13 | Anteprima Markdown su **OBSSv2.md reale** (35 000 righe, 2,4 MB, 4277 righe di tabella) | ✅ | Divisione in 161 parti in 2 ms (da 200 a 376 righe ciascuna, nessun taglio dentro le tabelle); ogni parte si analizza in **meno di 0,9 ms**, con al massimo 134 blocchi. L'analisi del documento intero costerebbe 871 ms e 12 936 blocchi, ed è ciò che la divisione evita |
| 2026-12-13 | **Crash scrivendo in OBSSv2.tex** (trovato dal benchmark su documento reale) | ✅ | L'evidenziazione della coppia di parentesi tagliava il testo 32 byte prima e dopo il cursore senza guardare i confini di carattere: con una lettera accentata sul bordo, panic e chiusura dell'editor. Ora la finestra (`pair_window`) si allarga al confine di carattere. Corretta anche la sottolineatura delle diagnostiche di compilazione, che poteva finire a metà di un carattere e copiava l'intero testo (3 MB) a ogni aggiornamento anche senza diagnostiche. Test `pair_window_never_splits_a_character` (99 posizioni su 120 andavano in panic col codice vecchio) |
| 2026-12-13 | RAM nella barra di stato: 25 MB mostrati contro 82 MB reali | ✅ | La lettura era corretta (`/proc/self/statm`, residente come `VmRSS`), ma il primo campione veniva preso prima di aprire i documenti e disegnare la finestra; con un documento grande il tick successivo arriva solo dopo 60 s, e intanto la barra mostrava il valore dell'avvio. Ora si ricampiona 2 s dopo l'avvio (`Msg::UsageRefresh`) |
| 2026-12-13 | **Digitazione su documenti grandi nell'app vera** (Xvfb, `tools/bench/bench_ui_latency.py --document`, cursore a metà documento) | ✅ | Il lexer da solo costava 0,16 ms, ma l'app intera impiegava **227 ms per tasto (p95 435)** su OBSSv2.tex. Campionando lo stack con gdb durante la digitazione sono emerse quattro cause, tutte nel thread dell'interfaccia: (1) l'autocompletamento rileggeva tutte le parole del documento a ogni tasto, due volte; ora `WordIndex` le tiene a blocchi da 32 KB e rianalizza solo i blocchi cambiati (test di equivalenza con la scansione completa); (2) l'indice LaTeX (etichette, citazioni) si ricostruiva sull'intero progetto ogni 400 ms, con picchi di 120 ms; ora si ricostruisce in un thread di sottofondo e intanto si usa il precedente; (3) la radice di progetto si risolveva rileggendo il file da disco due volte a ogni tasto; ora è in cache per data e dimensione del file; (4) la ricerca della coppia `\begin`/`\end` tokenizzava tutto il documento; ora parte dal cursore (test di equivalenza con la versione vecchia su ogni posizione). Più la copia in minuscolo dell'intera mappa delle frequenze a ogni tasto, ora tenuta dall'indice. Risultato (mediana / p95): **OBSSv2.tex 227/435 → 8,7/22 ms; SADE-Incantesimi.tex 76/135 → 5,7/14 ms; OBSSv2.md 71/84 → 3,6/4 ms**. RAM dopo 100 tasti: 118 MB su OBSSv2.tex |
| 2026-12-13 | Autocompletamento verificato sull'app vera e in un test di integrazione | ✅ | Test `completion_suggestions_on_a_large_document` (documento da 600 KB): parole del documento e accettazione, parola nuova appena scritta, etichetta appena aggiunta in `\ref{` (dall'indice in sottofondo), filtro per prefisso, citazioni, comandi. Su OBSSv2.tex in Xvfb: parole, etichette con la sezione accanto, comandi. La prova ha trovato tre difetti preesistenti, corretti: **(a)** le chiavi `\bibitem{…}` di `thebibliography` non venivano raccolte, quindi non erano suggerite e ogni `\cite` verso di loro risultava non definito (`scan_bibitems`, test `bibitem_keys_are_citable`); **(b)** il popup era una finestra fissa al centro con titolo e ×; ora è un elenco compatto sotto il cursore, o sopra quando in basso non c'è spazio, come il QCompleter di NotePadPQ (Esc chiude); **(c)** il `\\` di fine riga restava attaccato alle parole (`incantatore\\` tra i suggerimenti), perché la regola upstream `[\w\\]{2,}` lo includeva: ora un backslash apre un comando ma chiude una parola |
| 2026-12-13 | **makeindex non generava mai l'indice** (trovato compilando davvero sul 134) | ✅ | Riceveva il percorso assoluto del `.idx`; con TeX Live (`openout_any = p`) `makeindex` rifiuta di scrivere un percorso assoluto («Not writing to /…/doc.ind»). Ora gli ausiliari (makeindex, makeglossaries, nomencl) ricevono i file per nome e girano nella cartella dei file ausiliari, anche quando è una cartella di output separata. Nuovi test `crates/oxi-build/tests/live_tools.rs`, che si saltano da soli senza TeX Live: compilano con pdfLaTeX, XeLaTeX, LuaLaTeX e latexmk, controllano PDF e SyncTeX nativo (avanti e indietro) e makeindex, e verificano che un errore LaTeX vero punti alla sua riga. Resi stretti anche i test di chktex (avviso alla riga giusta), latexindent (formatta o spiega perché no) e hunspell (refusi italiani veri) |
| 2026-12-13 | Anteprima Markdown: **il ▶ andava premuto due volte** | ✅ | Riprodotto a vista su OBSSv2.md: i messaggi mostravano che il secondo clic non arrivava al pulsante. Il ▶ stava dopo l'etichetta «Parte k di n · righe a–b», che si allarga passando da «righe 1–229» a «righe 230–443»: il pulsante si spostava di circa 14 px e il clic successivo nello stesso punto cadeva sul testo. Ora ◀ ▶ sono affiancati in posizione fissa prima dell'etichetta; verificato con tre ▶ e un ◀ consecutivi nello stesso punto (parti 2, 3, 4, 3). Test `markdown_part_buttons_advance_every_time` per la logica |
| 2026-12-13 | Test intermittente `preferences_buttons_are_visible_on_every_tab_at_the_default_size` | ✅ | Due test usavano la stessa cartella temporanea (`vista-preferenze`): eseguiti in parallelo, uno la cancellava mentre l'altro ci preparava il repository git, e falliva a caso. Cartella rinominata; nessun altro nome duplicato |
| 2026-12-13 | **Autocompletamento LaTeX intelligente**: confronto e progetto | ✅ | Confronto con NotePadPQ, TeXstudio, LaTeX Workshop e Overleaf in `docs/completion.md`. Banco di prova OBSSv2.tex. Corrispondenza a livelli: prefisso, inizio di segmento (`cap` → `sec:capitolo`), sottosequenza solo per comandi e chiavi composte (`\tbf` → `\textbf`). Prima i comandi LaTeX standard: precedenza a dizionari e CWL più una classifica dei comandi più comuni. Contesto: formula (`$\fr` → `\frac{}{}`; fuori formula `\sec` non nasconde più `\section`) e preambolo (`\ne` nel testo → `\newpage`, non `\newcommand`). Frequenza nel documento con maiuscole esatte per i comandi (`\foreach` non spinge più `\ForEach`). Una voce per comando, nella forma senza opzionali (`\caption{}`). Tab passa all'argomento successivo e poi fuori. La parola che si sta scrivendo non viene più proposta a sé stessa. `\label{` propone `sec:`/`fig:`/`tab:` + titolo o didascalia |
| 2026-12-13 | Autocompletamento: **proposta logica per ciò che precede e per frequenza d'uso** | ✅ | Bigrammi di comandi calcolati in sottofondo con l'indice: dopo `\begin{description}` viene `\item`, dopo `\end{tabularx}` `\smallskip`, dopo `\incantesimo{…}` `\noindent`. Modello degli argomenti per comando: per frequenza (`\textbf{` → `Livello` ×365, `\stepcounter{` → `inclvdue`) e per successione (dopo `\textbf{Lista}` → `Livello`, primo campo dopo `\begin{tabularx}` → `Lista`, `\item[\textbf{` → `Caratt.`). Ambienti per numero di usi; per `\end{` sempre quello aperto. Test `completion_follows_obss_sequences_and_prefers_standard_commands` con 24 casi reali su OBSSv2: tutti al primo posto. Costo per richiesta 2–5 ms |
| 2026-12-13 | **Macro xparse e macro che creano ancore, etichette e voci d'indice** | ✅ | `\NewDocumentCommand` non era riconosciuto: `\mostro`, `\incantesimo`, `\feat`, `\oggettomagico` di OBSSv2 mancavano dai suggerimenti. Ora l'indice legge anche il corpo delle macro: se contiene `\hypertarget{#1}`, `\label{#1}` o `\index{#1}`, ogni uso definisce un'ancora, un'etichetta o una voce. Su OBSSv2 `\hyperlink{` propone 1 470 ancore (prima ~280, più chiavi spazzatura per posizioni sfasate da commenti con lettere accentate). `\pageref{Aiuto}` non è più «non definito» e porta all'incantesimo. `\index{` propone le 2 375 voci esistenti |
| 2026-12-13 | Autocompletamento: **`\beg` + ambiente scriveva `\begitemize}`** | ✅ | Il popup ambienti aperto da `\beg`/`\en` inseriva il nome dopo il token parziale. Ora sostituisce il token e scrive `\begin{itemize}…\end{itemize}` (o `\end{…}`); verificato nel test su OBSSv2. Corretto anche `\item[\textbf{`, che veniva preso per un'opzione di `\item` e non proponeva nulla |
| 2026-12-13 | Autocompletamento: costo misurato nell'app vera | ✅ | Stesso PC, OBSSv2.tex, 80 tasti a metà documento, binario precedente e nuovo alternati. Mediana per tasto 9,0 → 9,1 ms, media 12,4 → 11,8 ms. RSS all'apertura 79 → 87 MB (indice con bigrammi e macro); dopo la digitazione stesso intervallo (144–178 MB contro 154–169). Una prima versione costava +1,5 ms: la ricerca di `\begin{document}` a ogni tasto (ora posizione in cache, verificata in tempo costante) e il confronto per segmenti su ~40 000 parole di prosa (ora solo prefisso per le parole; «Incan» 6,7 → 3,3 ms per richiesta). Sul 134: mediana 7,5 ms, p95 17 ms |
| 2026-12-13 | X-6 chiuso: **anteprima Markdown dei documenti grandi** | ✅ | Oltre 600 righe l'anteprima mostrava solo il sorgente. Ora il documento si divide ai titoli in parti da 200–600 righe (mai dentro un blocco di codice, al massimo 2000); si analizza e si mostra solo la parte del cursore, che la segue mentre ci si sposta; ◀ ▶ sfogliano le parti. Verificato a vista su un libro da 50 000 righe (250 parti): resa ricca, RSS 82 MB, CPU a riposo 0. Test `markdown_50k_lines_is_previewed_in_parts` |
| 2026-12-13 | Prestazioni: lavoro per fotogramma | ✅ | (1) La barra principale ricostruiva e ritraduceva a ogni ridisegno tutto il catalogo comandi (~0,2 ms): ora una volta per ciclo di update; `view()` misurato **1,11 → 0,78 ms** (−30%). (2) La barra di stato copiava la selezione a ogni fotogramma (Ctrl+A su 3 MB = 3 MB copiati per ridisegno) e, con un obiettivo di scrittura, contava le parole di tutto il file: ora i conteggi si rifanno solo quando cambiano revisione o selezione. (3) I diagnostici facevano due `canonicalize` (chiamate di sistema) per ogni riferimento e citazione del progetto: ora uno per file distinto. (4) «Strumenti LaTeX esterni» lanciava 4 processi `--version` nel thread della UI (latexindent è Perl) e «Verifica toolchain» una dozzina: ora ricerca nel `PATH` e rapporto in un thread a parte |
| 2026-12-13 | P-08 Git: pannello a pari con NotePadPQ | ✅ | Nuovo `git_panel.rs` come `_GitPanel` upstream: intestazione repo/branch (clic = cambio branch), «Repo…» per scegliere la cartella, ↻; Pull/Commit/Push/Stash (+ ⋯ con fetch e ripristino stash); schede Status (☑ stage/unstage per file, icone ✎＋－?➜!, menu contestuale con diff, apri, «Apri su GitHub/GitLab», «Annulla modifiche…» con conferma), Log (60 commit, clic = dettaglio), Diff (staged/worktree, colori + − @@), Branch (★ corrente, checkout con guardia, nuova), Config (identità, token GitHub/GitLab nel file segreti 0600, config locale); registro operazioni verde/rosso. Dialogo di commit: messaggio obbligatorio, file preselezionati (in stage, altrimenti diversi dal remoto; i nuovi no). La radice segue il file attivo. Bug trovati: la sezione `[git]` dei segreti veniva scritta ma ignorata alla rilettura (schema); il campo messaggio non aveva il focus. Verificato in Xvfb su repo di prova (commit di 2 file su 3 riuscito) e test `git_panel_commits_chosen_files_and_shows_log_diff_discard` | Resta SVN (P-08b) |
| 2026-12-13 | F-05 pannello Build a pari con NotePadPQ | ✅ | Nuovo `build_panel.rs` come `BuildPanel` upstream: barra «Profilo:» (etichetta) e «Override:» (automatico o un profilo, salvato per estensione), Compila/Esegui/Build, Stop (rosso, attivo solo durante la build), Pulisci, errore ▲▼, «Analizza log con AI», «Terminale»; extra OxiPad (Copia log, Profili…, Pulisci ausiliari, LSP) nel menu ⋯. Riga di stato «Pronto.» / «▶ Compila in corso — profilo: …» / ✓ ✗ con durata. Schede in basso Log / Errori (N) / Diagnostica / Task; Errori con colonne File/Riga/Messaggio/Origine. **Task**: comando libero con variabili del profilo (`${FILENAME}`…), ▶ Esegui / ■ Stop / PTY / ↺, task del progetto con origine (`[Makefile] make test`), clic = nel campo, doppio clic = esegue; output colorato (errori rossi, avvisi gialli, ✓/✗ finale); con PTY un campo invia l'input al processo. **Analizza log con AI**: modello, istruzione, anteprima degli ultimi 3000 caratteri («verrà inviato intero»), richiesta asincrona (prima i plugin bloccavano l'interfaccia), risposta copiabile. Corretto «uscita Some(127)» → «uscita 127». Test `build_panel_runs_tasks_with_input_and_stop_and_analyzes_log`; verificato in Xvfb (make test dal doppio clic, dialogo AI) | |
| 2026-12-13 | F-04 **terminale vero** | ✅ | `terminal_emu.rs` su `alacritty_terminal` (ADR-0016): colori 16/256/RGB, grassetto/corsivo/sottolineato/inverso, cursore a blocco, schermo alternativo, cronologia 10 000 righe con rotella, risposte al programma (posizione cursore), incolla con bracketed paste (Ctrl+Maiusc+V), Copia, Pulisci (Ctrl+L), Riavvia, Stop (torna il log). Terminale unificato come 2.3.1: dentro il pannello Build, con il log della build ripetuto sopra il prompt. Righe e colonne dall'area misurata (`sensor`), PTY ridimensionata. Tasti xterm: frecce in modalità applicazione, Ctrl/Maiusc/Alt sulle frecce, F1–F12, Ins/Canc/PagSu/PagGiù, Maiusc+Tab. **Bug trovati**: (1) i caratteri con Maiusc arrivavano senza (`:`→`;`, `|`→`\`) perché si usava il tasto «nudo» di iced invece del testo prodotto — anche nel vecchio terminale; (2) Esc e F10 venivano presi dall'app (uscita dal terminale, menu) invece di arrivare a vim/htop; (3) un carattere UTF-8 spezzato fra due letture della PTY diventava «�». Verificato in Xvfb: `htop` a pannello pieno e F10, `vi` con Esc e `:q!`, `a|b:c àèì`, box-drawing. Test `terminal_emulator_gets_shifted_characters_and_colors` e 4 test del modulo | |
| 2026-12-13 | SVN fuori ambito | ✅ | Decisione dell'utente (ADR-0016): il pannello SVN di NotePadPQ 2.3.1 non si porta | |
| 2026-12-13 | Collaudo dei menu bloccato dal terminale vero | ✅ | `every_menu_item_works` restava appeso per sempre su «Visualizza › Terminale»: la voce ora avvia la shell vera e il flusso del suo output non finisce mai, mentre il collaudo aspettava la fine di ogni task. Ora `drive` raccoglie per 3 s l'output quando c'è una shell viva e il controllo della voce verifica che il terminale sia aperto nel pannello Build, poi lo chiude. Corretta anche la spunta del menu, che guardava la vecchia scheda «Terminale» | |
| 2026-12-13 | P-11 **visualizzatore PDF in una scheda** | ✅ | Nuovo `pdf_tab.rs` come `pdf_viewer_widget.py`: «Plugin › Visualizzatore PDF › Apri PDF…», File › Apri, trascinamento e sessione aprono il PDF in una scheda (riusata se già aperta), non più in una finestra modale. Barra: miniature/segnalibri, scorrimento continuo o pagina singola (la rotella cambia pagina), ◀ campo pagina / N ▶, link visibili, zoom Auto (larghezza, max 125%), 25–400%, larghezza pagina, intera pagina, −/+ (Ctrl+−/Ctrl++), stampa (`lp`), ricerca (Ctrl+F, «n/N» o «Nessun risultato», risultato corrente in arancione), lente, apertura esterna. Tasti PagSu/PagGiù, frecce, Inizio/Fine. Barra di stato «SOLA LETTURA · PDF · Zoom % · Pagina n di N». Il PDF ricompilato si ricarica da solo. **Meglio di upstream**: solo le pagine visibili (±2) restano in memoria, disegnate in thread; testo per la ricerca estratto con hayro (nuovo `PdfDocument::page_text`), senza PyMuPDF. **Bug trovati**: (1) i link di molti PDF (dblatex, pdfTeX) non portavano da nessuna parte — azione indiretta `/A n 0 R`, albero dei nomi con `/Kids`/`/Limits` e `/Dests` del catalogo non erano gestiti; (2) le ombre di iced uscivano dallo scrollable e sporcavano barra e menu; (3) aprire miniature o ricerca riportava la vista a pagina 1; (4) `image::crop` di iced viene ignorato dal renderer software: la lente disegnava la pagina intera; (5) sotto X11 uno scatto di rotella valeva due pagine. Verificato in Xvfb su `maint-guide.it.pdf` (67 pagine): 444 risultati per «pacchetto», link dell'indice, lente, miniature, RAM 91–133 MB. Test `pdf_viewer_opens_in_a_tab_navigates_searches_and_reloads`, `page_text_finds_words_with_their_place`, `page_links_resolve_goto_action_and_named_dest` (esteso), `every_optional_field_has_the_upstream_text` | Restano etichette di pagina (`/PageLabels`) e selezione del testo (2.3.1) |
| 2026-12-13 | E-03 **tasto centrale e trascinamento del testo** | ✅ | Come QScintilla in upstream: la selezione fatta col mouse (trascinamento, doppio clic) va nella selezione primaria di X11 e il tasto centrale la incolla nel punto cliccato; un clic dentro la selezione seguito da trascinamento sposta il testo (con Ctrl lo copia), in **un solo passo di annullamento**, con il cursore a mano chiusa; clic senza trascinare = cursore nel punto. Verificato in Xvfb (incolla «beta», sposta «alfa», Ctrl+Z). Test `dragging_selected_text_moves_it_in_one_undo_step`, `middle_click_moves_the_caret_without_selecting` | |
| 2026-12-13 | E-09 **formula al cursore** (2.3.1) | ✅ | Come `_arm_inline_math_preview`: fermo il cursore in una formula (`$…$`, `\(…\)`, `\[…\]`, `$$…$$`, `equation`/`align`/`gather`/…) per 700 ms, sotto la riga compare la formula disegnata; sparisce uscendone o dopo 8 s; impostazione `editor/inline_math_preview` (attiva). Cerca la formula in ±30 righe, non nell'intero file. **Meglio di upstream** (matplotlib mathtext, solo la prima riga): composizione con LaTeX vero (`pdflatex`, `standalone`, con le macro di una riga del preambolo) disegnata da hayro, tutte le righe di `align`; senza `pdflatex` ripiega su `typst`; cache di 64 formule; si riarma solo se cursore o testo cambiano. Verificato in Xvfb sulla 134 (TeX Live 2026): integrale con frazione, `align` a due righe con `\R` → ℝ. Test `finds_the_formula_around_the_cursor_and_prepares_it`, `standalone_document_carries_the_preamble_macros`, `renders_a_multiline_formula_with_pdflatex` | |
| 2026-12-13 | P-09 **Visualizzatore Hex** | ✅ | Come `hex_viewer_plugin.py`: voce unica Plugin › Visualizzatore Hex (Ctrl+Alt+H, spunta) che apre un dock con il file della scheda attiva, righe `offset  16 byte  │ascii│`, «⟳ Carica file corrente», «Cerca byte (hex)» in un thread annullabile («Annulla»), «Offset iniziale», ricarica al cambio scheda. **Meglio di upstream** (si fermava ai primi 4 MB in un QTextEdit): si leggono dal disco solo le righe visibili, a qualunque offset; offset anche in esadecimale (`0x60000`); ricerca anche di testo tra virgolette, con Invio ripetuto alla successiva e i byte trovati evidenziati in hex e ASCII; documenti non salvati visti dalla memoria; funziona anche sulle schede PDF; la colonna dei dock si allarga a 610 px (max metà finestra). Dock 8: maschera dei dock in sessione passata da `u8` a `u16`, le sessioni vecchie restano leggibili. Verificato in Xvfb su un PDF da 410 KB (ricerca 0x3A → 0x163, rotella, offset, slider; RAM 102 MB). Test `parses_hex_text_and_offsets`, `search_finds_a_sequence_across_chunk_borders` (sequenza a cavallo di due blocchi da 4 MB, annullamento), `the_dock_reads_only_the_visible_rows` | |
| 2026-12-13 | P-04 **Cronologia appunti** | ✅ | Come `clipboard_history_plugin.py`: scheda Clip con «Ultimi 50 elementi copiati:», «Filtra cronologia…», «Svuota», lista con anteprima di 120 caratteri, riquadro con i primi 300 caratteri della voce scelta, «N elementi» / «n di N elementi», «Incolla selezionato», doppio clic per incollare (la voce torna anche negli appunti), menu «Incolla nell'editor / Copia negli appunti / Rimuovi dalla cronologia / Svuota cronologia»; 50 voci (erano 30), testi oltre 1 MB scartati. **Copie da altre applicazioni**: lette al ritorno in primo piano della finestra e ogni 1,5 s solo con la scheda Clip visibile (prima solo all'apertura). **Persistenza cifrata** come upstream (Fernet + keyring): ChaCha20-Poly1305 con chiave casuale in `secrets.toml` (`plugin/clipboard_history_key`, 0600), file `clipboard_history.enc` 0600 scritto in modo atomico, salvataggi raggruppati (750 ms) in un thread; caricamento al primo uso, le copie precedenti restano in cima. Nuove `oxi_crypto::{random_key, seal, open}` (senza KDF: la chiave è già casuale). Verificato in Xvfb: due copie con `xclip`, una dall'editor, filtro «fuori» → «1 di 3 elementi», doppio clic incolla due righe, riavvio → 3 elementi; RAM 58 MB. Test `history_keeps_fifty_filters_and_survives_a_restart_encrypted`, `double_click_pastes_into_the_editor`, `seal_round_trips_with_a_random_key_and_rejects_others` | |
| 2026-12-13 | P-00/D-05 **Gestione plugin** | ✅ | Come `PluginManagerDialog`: «Plugin › Gestione plugin...» apre una finestra (prima apriva il dock dei comandi) con tabella Nome / Versione / Abilitato (✓/✗), «Dettagli:» (Nome, Versione, Autore, Stato e descrizione), «Abilita», «Disabilita», «Apri directory plugin», «Chiudi». Un plugin disabilitato sparisce dal menu Plugin (con la sua scorciatoia), i suoi comandi sono rifiutati, il suo pannello si chiude; la scelta resta in `plugin/disabled`. 17 voci: i 15 integrati, più Cronologia appunti e Visualizzatore PDF, che upstream erano plugin, più i WASM firmati. **In più**: filtro per nome, tipo (integrato / WASM firmato), permessi richiesti (file, rete, processi esterni), numero di comandi, conteggio dei disabilitati; il manifest WASM accetta `description` e `author` facoltativi. Verificato in Xvfb: filtro «hex», Disabilita → ✗ e voce sparita dal menu. Test `disabling_a_plugin_hides_it_and_survives_a_restart` | |
| 2026-12-13 | P-16 **Ricerca Web** | ✅ | Come `websearch_plugin.py`: Plugin › Ricerca Web › «Web Search» (apre/chiude il dock «Ricerca Web»; con selezione o parola al cursore la cerca subito) e «Impostazioni Ricerca Web…». La finestra ha «Motori integrati» (Wikipedia, Google, StackOverflow, Reddit, DuckDuckGo, GitHub, da spuntare) e «Motori personalizzati» (Nome, URL con `{query}`, Aggiungi/Rimuovi, OK/Annulla), salvati in `websearch/enabled_engines` e `websearch/custom_engines` (JSON come upstream). Il menu contestuale «Cerca su… "parola"» elenca solo i motori abilitati più i personalizzati; Wikipedia apre il dock. **Meglio di upstream** (Wikipedia mobile in un QWebEngineView/Chromium): voce dall'API MediaWiki in un thread (l'interfaccia non si blocca più: prima la chiamata era sincrona), testo con titolo e sezioni, «Altri risultati» cliccabili, «Apri nel browser», pulsanti per i motori esterni nel dock, lingua di Wikipedia presa da `i18n/language`; RAM 60 MB con la voce «LaTeX» caricata. Verificato in Xvfb con Wikipedia vera: Web Search su «LaTeX», tolto Google e aggiunto CTAN → il menu contestuale li rispetta anche dopo il riavvio. Test `parses_search_results_and_splits_the_article_into_sections`, `engines_follow_the_settings_and_custom_urls_get_the_query`, `a_result_arriving_late_is_ignored_and_errors_are_shown` | |
| 2026-12-13 | Menu fuori dalla finestra prima del primo ridimensionamento | ✅ | Lo stato partiva con una finestra 1200×800 mentre la finestra vera è 1200×750: senza evento di ridimensionamento (Xvfb, alcuni window manager) menu e sottomenu in basso sforavano di 50 px e le ultime voci restavano fuori. Ora entrambi usano `INITIAL_WINDOW`. Trovato provando «Cerca su…» con 6 motori | |
| 2026-12-13 | P-05 **Confronta e unisci** (F9) | ✅ | Come `CompareDialog` di `compare_plugin.py`, sostituisce il vecchio confronto (solo documento contro file, fermo a 2000 righe). **Sorgenti**: A, B (e Base) scelte tra le schede aperte, «File…», «Appunti» (la voce «[Appunti]» si sostituisce), «⇄» scambia A/B. **Opzioni**: «Ignora spazi» (Non ignorare / Spazi a fine riga / Tutti gli spazi), «A 3 vie», «⇄ Confronta». **Navigazione**: «Differenze: N [i/N]» o «Nessuna differenza», statistiche `+aggiunte -rimosse ~cambiate` (a 3 vie: di un lato / uguali / conflitti), «▲ Prec.», «Succ. ▼», «Copia B ➔ A», «Copia A ➔ B», «Annulla» (50 passi), «⟳ Aggiorna» (rilegge schede e file). **Fondo**: «Modifica inline» (doppio clic sulla riga, Invio), «Salva A/B su file», «✅ Salva modifiche negli editor» (un passo di annullamento per scheda), «Chiudi». Scorciatoie Alt+←/→, Alt+↑/↓, Ctrl+Z, F5, Esc. Caratteri cambiati evidenziati solo tra righe simili (≥ 50%), a 3 vie conflitti in arancione. Il menu Plugin passa da sottomenu a voce unica F9 come upstream; «Strumenti › Confronta file...» e «Differenze dal salvato» aprono la stessa finestra. **Meglio di upstream**: si disegnano solo le righe visibili (nessun limite), numeri di riga su ogni lato, Base al centro. Durante la prova a video trovato e corretto un errore a 3 vie (un'aggiunta in fondo mappava A su tutto il file: falso conflitto). Verificato in Xvfb su due `.rs`: 3 differenze, copia A ➔ B con Alt+→, Ctrl+Z, 3 vie. **Manca** la colorazione della sintassi nei pannelli. Test `two_way_aligns_counts_and_merges_both_ways_with_undo`, `whitespace_modes_hide_space_only_changes`, `three_way_finds_one_sided_changes_and_conflicts`, `three_way_with_an_append_at_the_end_is_one_sided`, `opening_from_the_menu_uses_the_tabs_and_applies_back` | |
| 2026-12-13 | P-01 **AI Assistant** (Ctrl+Alt+A) | ✅ | Come `_AIPanel` di `ai_plugin.py`, in un dock a destra (prima era un comando prompt→risposta nel pannello Plugin). **Provider**: Anthropic (Claude), OpenAI, Google Gemini, DeepSeek, Ollama e LlamaCPP locali; «↻» ricarica i modelli dal provider, «⚙» apre «AI Assistant — Configurazione» con le chiavi (nel file segreti 0600, «Mostra»/«Nascondi»), gli URL locali e «Max token risposta». **Chat**: risposta in streaming (pezzi ogni 40 ms da un thread, «⏹ Ferma» chiude la connessione), Markdown con blocchi di codice veri, «▶ Pensieri» richiudibili con «Extended Thinking», «✏ Inline edit» (la risposta sostituisce la selezione o il file, Ctrl+Z annulla), «▶ System prompt» ricordato, stato «⟳ modello sta elaborando… (Ns)» e a fine risposta durata, token ↑/↓, costo e tok/s. **Azioni**: «Chiedi sul file», «✏ Chiedi sulla selezione», Spiega / Refactoring / Docstring / Correggi bug e «Altro ▾» (Ottimizza, Test unitari, Review, Traduci commenti), comandi /explain /fix /refactor /doc /test /review /optimize /file, «+ Contesto», «Allega file…» (testo fino a 200k caratteri; immagini fino a 5 MB solo per Anthropic e Gemini, come upstream), stima token e costo prima dell'invio, «⬇ Al file», «↔ Diff» (apre Confronta e unisci con la risposta come lato B), «Nuovo tab», «Copia», «↻ Rigenera», «Pulisci chat»; Ctrl+Enter invia. Il menu contestuale «Chiedi all'AI» usa lo stesso pannello. Avvisi come upstream per chiave mancante o di formato sospetto. **Meglio di upstream**: modelli Anthropic attuali (claude-opus-5-5 predefinito, sonnet-5-5, haiku-5-5, fable-5-2) con l'API `2026-10-21`, pensiero adattivo invece del `budget_tokens` che ora dà errore 400, ripiego lato server sui rifiuti per i modelli che lo accettano, avviso se la risposta è troncata dal massimo di token; nessun motore HTML; il «Test unitari» non impone pytest. Le emoji che il font non ha (📄 📎 📋 👁) sono diventate testo. **Manca** JetBrains AI (l'OAuth di upstream usa un client_id mai registrato da JetBrains) e la colorazione della sintassi nei blocchi di codice. Verificato in Xvfb con un server Ollama finto: «/fix» invia il prompt sul codice, risposta a pezzi, durata e 40 tok/s, «↻» elenca i modelli del server, «↔ Diff» apre il confronto; trovato e corretto durante la prova: la «/» digitata finiva anche nell'editor. Test `anthropic_streams_text_thoughts_and_usage_with_current_parameters`, `ollama_and_openai_compatible_streams_are_parsed_and_errors_shown`, `code_blocks_slash_commands_and_key_checks`, `the_panel_sends_through_the_dock_and_applies_the_answer` | |
| 2026-12-13 | P-07 **Navigatore FTP/SFTP/SMB** | ✅ | Come `_FtpPanel` di `ftp_browser_plugin.py`, in un dock (prima: solo elenco e download FTP da un URL nel pannello Plugin). Nuovo crate `oxi-remote`: FTPS esplicito e FTP con `suppaftp` (TLS rustls verificato con le radici web, MLSD quando il server lo ha), SFTP con `russh` + `russh-sftp` (Rust puro, niente libssh2/OpenSSL). **Dock**: profili «— Nessun profilo —» con ＋ ✎ ✕, password con «Ricorda», «Connetti»/«Disconnetti», percorso con «↑» e «⟳», elenco Nome / Dimensione / Data (cartelle prima, data locale), doppio clic entra o apre il file in una scheda (titolo = nome, finestra = `ftp://utente@host:porta/percorso`), **Ctrl+S sulla scheda ricarica il file sul server**; tasto destro Apri / Rinomina / Elimina (con conferma) / Nuovo file / Nuova cartella; «Annulla» durante le operazioni (i download si interrompono); stati come upstream («Connessione a …», «N elementi in …», «✓ Aperto», «✓ Caricato», «Upload fallito: …»). **Profilo connessione**: Nome profilo, Host, Porta (segue il protocollo), Utente, Password, Protocollo FTPS/SFTP/FTP/SMB, Directory remota, Dominio/Workgroup e Share SMB per SMB, «Consenti FTP non sicuro» per FTP; «Inserire l'host.» e «Inserire il nome della share SMB.». **Meglio di upstream**: SFTP controlla la chiave del server alla prima connessione e **rifiuta** quella cambiata (upstream accettava ogni chiave); la password si può ricordare nel file segreti (0600, mai nel profilo); SMB con `gio mount` (GVFS, niente sudo né password sulla riga di comando come `mount.cifs`) e la share si apre nel pannello File; le operazioni non bloccano l'interfaccia. Verificato **su server veri**: SFTP sulla 134 (crea cartella, scrive, elenca, legge, rinomina, annulla un download, elimina, seconda connessione con chiave nota, chiave alterata rifiutata) e FTP con pyftpdlib locale (anche password errata: «530 Authentication failed»); in Xvfb connessione, `www/index.html` aperto, modificato e salvato con Ctrl+S (il file sul server cambia), Rinomina. Corretto in prova: date in UTC invece che locali; la sezione `ftp` mancava dallo schema e la password ricordata spariva. **Manca** il terminale SSH interattivo e la voce «Carica su FTP» nel menu delle schede; la chiusura di una scheda remota modificata propone «Salva con nome» invece dell'upload. Test `oxi_remote::tests` (3), `live::a_real_server_lists_writes_reads_renames_and_removes` (`#[ignore]`, con `OXIPAD_REMOTE_TEST`), `ftp_panel::tests` (2) | |
| 2026-12-13 | P-15 **Foglio di calcolo** in una scheda | ✅ | Come `SpreadsheetWidget` di NotePadPQ (prima: solo una griglia CSV nel pannello in basso, XLSX/ODS importati come testo e salvabili solo in CSV). XLSX/XLS/ODS si aprono come foglio; per CSV/TSV la domanda di upstream «Apri file CSV» («Usa plugin foglio di calcolo» / «Apri come testo semplice» / «Annulla»), con «Ricorda la scelta»; «Plugin › Foglio di calcolo › Apri foglio…» apre direttamente la griglia. **Scheda**: «+ Riga» (sotto la selezione), «+ Colonna», «− Colonna sel.», «− Righe sel.», «Filtro» (tutte le colonne o una, conteggio righe), «Salva», «Esporta/Salva come…» (XLSX, ODS, CSV, TSV), «→ PDF», «→ Markdown», «→ tabularx» (con «Quante righe vuoi esportare?» e, se ci sono più fogli, «Tutti i fogli»), «Grafico» (Barre / Linea / Torta, «Salva immagine…» in PNG o SVG); separatore e «Prima riga come intestazione colonne» per i CSV; barra «fx ▾» con le funzioni per categoria, indirizzo della cella e formula (clic su una cella mentre si scrive una formula inserisce il riferimento); clic sull'intestazione ordina crescente → decrescente → nessuno, Maiuscolo+clic ordina per più colonne (▲1 ▼2); tasto destro sull'intestazione «Rinomina colonna…» / «Elimina colonna»; barra dei fogli; stato «Selezione: 4r × 3c (12 celle) \| Somma \| Media \| Min \| Max \| Num». **Formule** (`oxi-spreadsheet::formula`) con la grammatica di upstream (`+ - * / ^ & %`, confronti, `VERO`/`FALSO`, `$A$1`, intervalli) e le sue 20 funzioni più `MEDIAN`, `PRODUCT`, `MOD`, `POWER`, `IFERROR`, `AND`, `OR`, `NOT`, `COUNTIF`, `SUMIF`. **Meglio di upstream**: gli errori si propagano (`#DIV/0!` dentro una `SUM` non diventa 0), `#NOME?` per le funzioni sconosciute, ogni formula calcolata una volta; il salvataggio XLSX/ODS conserva **tutti** i fogli (upstream scriveva solo quello aperto e perdeva gli altri) e scrive le formule come formule (anche in ODS, in OpenFormula); annulla/ripeti (Ctrl+Z/Ctrl+Y), copia/incolla di intervalli come TSV (con LibreOffice/Excel), Canc svuota, si scrive direttamente sulla cella, frecce/Tab/Pag/Home/Fine, Ctrl+A, Ctrl+F; griglia virtualizzata in verticale e in orizzontale; la sessione ricorda i CSV aperti come foglio. Verificato in Xvfb: CSV con «;» → domanda → griglia, `=SUM(B1:B6)` = 8820,5, Maiuscolo+clic e Maiuscolo+frecce estendono la selezione con le statistiche giuste, grafico a barre e a torta, filtro «ri», ordinamento decrescente; XLSX a due fogli ricalcolato da LibreOffice: ordinamento ▲, ciclo mostrato come `#REF!` in rosso, Ctrl+S → riletto con openpyxl, entrambi i fogli presenti e formula scritta come `=SUM(B2:B5)`. Corretto in prova: barra della formula vuota all'apertura, opzioni CSV che andavano a capo, freccia d'ordinamento tagliata. **Manca**: le formule di un XLSX si leggono come valori (come upstream, `data_only`), larghezza colonne non trascinabile, spostamento di righe/colonne trascinando. Il vecchio pannello «Data» resta per le schede di testo CSV. Test `oxi_spreadsheet` (15: formule, cicli, catena di 2000 celle, XLSX/ODS con due fogli, Markdown, tabularx, ordinamento, grafici), `sheet_tab::tests` (4), `every_menu_item_works` | |
| 2026-12-13 | P-06 **Database** in una scheda | ✅ | Come `DBBrowserWidget` di NotePadPQ (prima: solo SQLite in sola lettura, comandi del plugin senza scheda). Menu Plugin › Database › «Nuova connessione…» (nome, tipo SQLite / PostgreSQL / MySQL-MariaDB, file con «…» oppure host, porta predefinita per tipo, database, utente, password; «Testa connessione» in un thread con ✓/✗), «Connessioni salvate…» (Connetti, doppio clic, Modifica, Elimina con conferma, + Nuova…), «Gestione driver…» (driver integrati, niente pip). Connessioni nell'impostazione `db/connections`, password nel file segreti (0600). **Scheda** per connessione (riaprirla la riattiva): albero dello schema con tabelle/viste, colonne e tipi, filtro, doppio clic inserisce il nome, menu della tabella come upstream (SELECT … LIMIT 100, SELECT * tutto, Conta righe, Mostra struttura, Copia nome, Genera INSERT, Genera DROP TABLE, Esporta tabella…); più schede «Query N» (+ Query, Ctrl+T, ×); editor SQL colorato (parole chiave, stringhe, numeri, commenti) con F5 / Ctrl+Invio (selezione) e Ctrl+Spazio che completa con parole chiave, tabelle e colonne; Esegui, ✕ Annulla, Pulisci, Esporta…, Cronologia (50 query in `db/query_history`, Cancella cronologia); risultati a pagine di 100 righe con ◀ ▶ e «Righe 101–200 (altre…) · 0,02 s»; modifica di una cella con doppio clic se la query è una SELECT semplice da una tabella: UPDATE con i valori originali della riga, annullato se toccherebbe più di una riga; esportazione con il dialogo di upstream (formato, separatore, codifica utf-8 / utf-8-sig / latin-1 / utf-16, intestazione, pagina corrente / tutte le righe / prime N). «Generazione query AI» usa provider, modello e chiave dell'AI Assistant con il prompt di upstream. **Meglio di upstream**: `NULL` mostrato e salvato come `NULL` (upstream lo confondeva con la stringa vuota) e «Imposta NULL» nel menu della cella; una connessione per scheda invece di una per query; annullamento vero sul server (`interrupt` SQLite, `CancelToken` PostgreSQL, `KILL QUERY` MySQL); esportazione anche in Markdown e JSON; intestazione dei risultati sempre visibile e griglia virtualizzata; messaggio vero del server negli errori PostgreSQL. Verificato in Xvfb con SQLite (320 clienti, 1000 ordini): connessione salvata e ritrovata dopo il riavvio, query con commento finale, menu della tabella, pagina 101–200, modifica «Torino» → «Genova» riletta dal file, completamento «or» → ordini/OR/ORDER, dialogo di esportazione; con PostgreSQL 17 in Docker: «Testa connessione» ✓, `pg_sleep(20)` annullata in un secondo («Annullata.»). Corretto in prova: un commento `--` finale rompeva la paginazione («incomplete input»), errori PostgreSQL mostrati come «db error», intestazione che spariva scorrendo. **Manca**: Oracle (ADR 0017), TLS per PostgreSQL, il selettore di file dell'esportazione non verificabile in Xvfb (scrittura coperta dai test); «Genera SQL» non provato dal vivo (nessuna chiave AI in prova). Test `oxi_db` (3 + 1 dal vivo provato su PostgreSQL 17 e MariaDB 11: schema, paginazione, NULL, UPDATE, annullamento, errori), `db_tab::tests` (3), `every_menu_item_works` | |
| 2026-12-13 | P-12 **REST Client** nel pannello in basso | ✅ | Come `_RestPanel` di `rest_client_plugin.py` (prima: una sola richiesta da testo). Plugin › REST Client (Ctrl+Alt+R come etichetta; il tasto resta a riferimento/rotazione per DEC-4) apre la scheda «REST» del pannello in basso. Nuovo crate `oxi-rest` (ureq + rustls). Sinistra: Collection a cartelle (+dir, +, clic carica, tasto destro Rinomina / Sposta in cartella / Elimina) e Cronologia (50, senza doppioni; clic carica, tasto destro Rimuovi / Svuota). Barra: + Nuova, Wizard (4 passi, Annulla ripristina), Importa cURL (-X -H -d --json -F -u -A -b -k -L -I -m …), Salva / Carica `.http` (`###`, formato VS Code; segreti omessi), Ambienti (profili con variabili `{{VAR}}`), ▶ Runner (richieste spuntate, ambiente, ritardo ms, Stop, risultati con test), Snippets (cURL / Python / JavaScript; Copia, Inserisci nell'editor). Nome richiesta + «Salva nella collection» (aggiorna quella caricata); metodo, URL (Invio invia), Invia/Stop; Timeout 1–300 s, SSL verify, Redirect. Schede Params (✔ chiave valore, sincronizzate con l'URL), Auth (Nessuna, Bearer, Basic, API Key con nome header, OAuth 2.0 client_credentials; Mostra valore), Body (JSON, XML, Form, Multipart con file, Testo; Formatta), Headers, Pre-request (dichiarazione JSON `{"T": {"from": "response.json.a.b"}}`, mai codice). Risposta: badge di stato colorato, ms, dimensione; Copia, Apri in editor (con evidenziazione JSON/XML/HTML), Al cursore, Salva; schede Body / Headers / Cookies (da Set-Cookie) / Raw / Tests (lista JSON status, body_contains, json_path + equals, max_elapsed_ms; esito ✓/✗ e «test 2/3» nello stato); Pretty. Limite 50 MB. **Meglio di upstream**: richiesta e risposta affiancate (il pannello è largo e basso); la bozza in corso e la scheda si ritrovano al riavvio; i segreti (valori di autenticazione, segreto OAuth, header e variabili con nomi sensibili) vanno nel file segreti 0600 e i dati restano puliti (upstream li redigeva perdendoli); JSON formattato mantenendo l'ordine delle chiavi del server; JSON colorato in body, pre-request, test e risposta; risposte oltre 4 MB mostrate in parte (tutto con Salva/Apri in editor); il Runner mostra le righe mentre procede. Verificato in Xvfb contro un server locale: invio con Invio nell'URL, 200 OK in 9 ms, parametri aggiunti dall'URL, cronologia, bozza ritrovata dopo il riavvio, schede Headers, Snippets, Salva nella collection e Runner («✓ 200 GET … Completato: 1 riuscite, 0 fallite»). Corretto in prova: i tasti scritti nei campi arrivavano anche all'editor (ora un clic nella scheda prende la tastiera, un clic nell'editor la restituisce), chiavi JSON riordinate, pulsanti della risposta fuori dal riquadro, riquadro del Runner stretto. **Notato, non del REST**: con la vista divisa una riga chiara (bordo dell'editor) attraversa i dialoghi sovrapposti, anche «Gestione plugin». **Manca**: OAuth 2.0 non provato contro un server vero; Stop abbandona la risposta ma non chiude la connessione (ureq 2 non si interrompe). Test `oxi_rest` (4: invio con variabili/auth/parametri, cookie, test e pre-request; multipart ed errori; cURL, .http, snippet; segreti), `rest_panel::tests` (3), `every_menu_item_works`, `menubar_order_and_shortcuts_match_the_live_reference` | |
| 2026-12-13 | P-14 **Cerca PQ** nel pannello in basso | ✅ | Come `_SearchResultsPanel` di `search_results_plugin.py` (prima: due comandi testuali del plugin, nessun pannello). Plugin › Cerca PQ (Ctrl+Alt+F come etichetta: il tasto resta a «Cerca e Sostituisci nella directory», doppione già upstream) apre la scheda «PQ» del pannello in basso; con una selezione su una riga la usa come ricerca. Motore nuovo `oxi_search::pq` (regex con semantica Python di `oxi_regex`, `ignore` + `globset`). **Cerca nel documento**: Testo (smart: parole in AND, `-parola`/`!parola` in NOT, varianti tipografiche), Regex (ogni occorrenza), LIKE (SQL `%` `_`); Aa, \b, «+ Accoda», «Ricerca auto» (300 ms), «Aggiorna risultati automaticamente», «Nella selezione»; ▾ cronologia delle ultime 20 (Pulisci cronologia); ✓/✗ con l'errore della regex mentre si scrive. **Cerca nei file**: percorso con «…», glob (vuoto = tutti; con `/` sul percorso relativo), Ricorsivo, Nascosti; file binari saltati, limite 10 000, «■ Stop». **Filtra nei risultati**: Grep (AND/NOT), Regex, LIKE, dal vivo. Albero ricerca → file (con cartella) → «riga N col C» e testo con l'occorrenza in grassetto colorato; clic apre il file alla riga e seleziona l'occorrenza; ◀ ▶ e F4 / Shift+F4 con la tastiera nella scheda; Espandi tutto, Comprimi tutto, Pulisci; occorrenze evidenziate nell'editor. **Sostituisci con**: selezionato, tutti nel documento (annullabili, gruppi `\1` alla Python, risultati aggiornati), «Sostituisci in tutti i file» con conferma (scrittura atomica, binari / non UTF-8 / collegamenti / file cambiati nel frattempo saltati). Menu contestuale: Vai alla riga, Copia testo riga, Copia posizione, Copia tutti i risultati, Copia come CSV (`file,riga,colonna,testo`), Sostituisci questa / tutte, Pulisci. Opzioni e cronologia in `pq/state`. **Meglio di upstream**: albero virtualizzato (10 000 righe senza rallentare); occorrenza in evidenza nella riga del risultato; «Nella selezione» riporta le colonne della riga intera (upstream quelle del pezzo selezionato); «Sostituisci in tutti i file» salta i file aperti con modifiche non salvate e riallinea quelli aperti; ricerca e sostituzione nei file in un thread. Verificato in Xvfb su una copia di `pq.rs`: «matcher -fn» → 24 righe, «matcher» → 26 con la cartella del file, «Cerca nei file» (26 risultati in 2 file esaminati), clic alla riga 78 e F4 alla 80 con «Matcher» selezionato ed evidenziato. Corretto in prova: emoji di upstream (🔍 📂 📄 📋) mostrate come quadratini, tolte; F4 perdeva la tastiera dopo il primo salto. Test `oxi_search::pq` (3: modalità e AND/NOT, filtri, file con glob/nascosti/binari/limite e sostituzione CRLF), `pq_panel::tests` (2), `every_menu_item_works`, `menubar_order_and_shortcuts_match_the_live_reference` | |
| 2026-12-13 | P-17 **Editor BibTeX** tabellare | ✅ | Come `ui/bibtex_editor_dialog.py` di NotePadPQ 2.3.1 (prima: voce assente). LaTeX › Bibliografia › Editor BibTeX… apre il `.bib` attivo, altrimenti l'unico `.bib` della cartella del documento, una scelta fra quelli presenti o il dialogo di apertura (come `_open_bibtex_editor`). Tabella con Chiave, Tipo, Autore, Titolo, Anno, Rivista / Atti (journal → booktitle → publisher), DOI, URL modificabili nelle celle; «Aggiungi voce» (`newkeyN`, fuoco sulla chiave), «Elimina voce» (selezione dal numero di riga, Ctrl/Shift per più righe), «Salva», «Chiudi» con «Modifiche non salvate. Salvare prima di chiudere?» Salva / Scarta / Annulla (anche con Esc e clic fuori). Motore `oxi_bibtex::table` (commenti `%` ignorati mantenendo le posizioni, come `_blank_bib_comments`). **Meglio di upstream**: upstream al salvataggio riserializza *tutte* le voci e toglie le graffe ai valori (`{{TeX}}` perde la protezione, la macro `publisher = aw` diventa `{aw}`); qui si riscrivono solo le voci cambiate, e in quelle solo i campi toccati, con lo stesso rientro, allineamento dei `=` e virgola finale dell'originale; l'eliminazione non lascia righe vuote. In più: filtro delle voci (parole in AND su tutte le colonne), ordinamento cliccando l'intestazione (▲ ▼ nessuno), chiavi doppie o non valide in rosso, salvataggio bloccato se chiave o tipo renderebbero il file illeggibile, `*` sulle righe cambiate; se il `.bib` è aperto in una scheda si parte dal suo testo (anche non salvato) e la modifica passa da lì, annullabile, poi la scheda viene salvata; tabella virtualizzata; file non UTF-8 rifiutati invece di essere corrotti. Verificato in Xvfb da `main.tex` con un `refs.bib` di prova: anno 1905 → 1906, eliminato il doppione `knuth84`, aggiunta `adams2001`, salvato: il diff tocca solo la riga dell'anno, la voce eliminata e la nuova in coda; ordinamento per chiave. Corretti in prova: colonne Anno e Tipo troppo strette; dopo «Aggiungi voce» con poche righe la tabella spariva (scorrimento oltre il massimo nella virtualizzazione, stesso difetto corretto nel salto F4 di Cerca PQ); allineamento dei `=` perso nella voce riscritta; righe vuote doppie dopo un'eliminazione. Test `oxi_bibtex::table` (4), `bib_editor::tests` (2: su disco con filtro, ordinamento, validazione, aggiunta, eliminazione, chiusura; dalla scheda aperta con scelta fra due `.bib`), `every_menu_item_works`, `menubar_order_and_shortcuts_match_the_live_reference` | |
| 2026-12-14 | P-10 **LanguageTool** completo | ✅ | Prima c'erano solo le tre voci di menu: il controllo era manuale, l'esito testo nel pannello dei plugin, i suggerimenti solo nel menu contestuale. Ora come `plugins/language_tool_plugin.py`: con «Attiva controllo LanguageTool» (voce a spunta, come la QAction di upstream) il documento attivo si ricontrolla 900 ms dopo l'ultima modifica e al cambio di scheda, anche all'avvio se era attivo; i problemi sono sottolineati con l'ondulata ambra di upstream (220,160,40, nuovo `DiagKind::Grammar`) ed elencati nella scheda «LanguageTool» del pannello in basso (stato, `riga:colonna - breve - messaggio`, clic per selezionare), che compare all'attivazione e sparisce alla disattivazione; «Controlla documento corrente» attiva se serve, mostra la scheda e controlla subito; il menu contestuale usa l'ultimo controllo («Sostituisci con: …», «Seleziona nel documento»). Motore nuovo `oxi_plugin::languagetool`: mascheramento LaTeX di upstream (commenti, `$…$`, `$$…$$`, `\[…\]`, `\(…\)`, ambienti matematici, argomenti dei comandi strutturali come `\label`/`\cite`/`\ref`; il testo dentro `\emph{…}` e `\section{…}` resta controllato, prima no) con i suggerimenti che cadono nel markup scartati; documenti di codice saltati («documento non di prosa»), `.bib`/`.sty` trattati come LaTeX; oltre il limite di caratteri il documento non viene inviato (prima veniva troncato); avvio del server con il «Comando» delle impostazioni e `--http --port` aggiunti, nuovi tentativi mentre carica i modelli, server fermato all'uscita come upstream; `OXIPAD_LANGUAGETOOL_URL` prima delle impostazioni, come il plugin. **Meglio di upstream**: le ondulate seguono il testo mentre si scrive (quelle toccate dalla modifica spariscono, le altre si spostano; upstream le lascia ferme fino al controllo seguente); correzione con un clic su «→ …» nel pannello; indirizzi web non segnalati. Corretto anche un difetto trovato in prova: il tooltip «Imposta la lingua di evidenziazione del file» compariva su «LanguageTool locale» e sul sottomenu contestuale «LanguageTool» (il prefisso «Language» combaciava con «LanguageTool»: ora parola intera). Verificato in Xvfb con un server finto che risponde come `/v2/check`: su un `.tex` sottolineate «bela», «sbagliatto» dentro `\emph{}` ed «erore» in prosa, non `\label{erore}` né `$… teh$`; scheda con tre righe e correzioni; scrivendo «Ecco: » a inizio riga le ondulate restano sulle parole; correzione dal pannello. Corretti in prova: l'endpoint delle impostazioni scavalcava la variabile d'ambiente; lo stato lungo spingeva fuori «Impostazioni...»; le ondulate restavano agli offset vecchi fino al ricalcolo delle diagnostiche. Test `oxi_plugin::languagetool` (4: mascheramento, URL e risposta, richiesta a un server HTTP finto), `lt_panel::tests` (3: flusso con sottolineature, menu contestuale, spostamento, correzione, selezione, disattivazione; LaTeX e codice; spostamento con lettere accentate), `submenu_tooltips_match_whole_words`, `every_menu_item_works` | |
| 2026-12-14 | F-01 **anteprima e visualizzatore PDF** | ✅ | (1) **Selezione di testo nella scheda PDF**, come `PdfTextSelector` di `ui/pdf_tools.py`: trascinando sulla pagina compare il riquadro (colori di upstream 66,133,244 a 60/180), al rilascio si prendono i glifi col centro nel riquadro (`pdf_tab::select_text`, posizioni già lette da `page_text`), il testo va negli appunti e lo stato dice «Testo copiato negli appunti (N caratteri)»; un clic sotto i 3 pixel non seleziona; cursore a I come upstream, lente invariata, i link catturano il loro clic. **Meglio di upstream**: dopo il rilascio le righe selezionate restano evidenziate (upstream toglie il riquadro), Ctrl+C ricopia la selezione, uscire dalla pagina col tasto premuto chiude la selezione invece di lasciarla appesa. (2) **Barra dell'anteprima** confrontata con `preview_panel.py` (`↺ ▶ ◀ ▶ 🔍− 🔍+ ↔ ⛶ ✂ 1:1 % ↗ ⇄ ↩ ⌖ 🔗 ↕`): mancava ↩ (clic nel PDF → sorgente), che c'era solo nelle impostazioni; ora è «● Inverso» nella barra. Il 🔗 diventava un quadratino ed era tagliato oltre il bordo nel pannello stretto: ora è «● Link» con lo stato, e le due righe vanno a capo invece di tagliare. Ritaglio (Taglio + margini) già presente. (3) **Struttura LaTeX senza PDF**, come `_populate_structure_tree`: nuovo `latex_structure.rs` con sezioni annidate, `\label` sotto la sezione che le contiene, «Figure (n)»/«Tabelle (n)» per file (senza contare quelle commentate, upstream le contava), un gruppo per file nei progetti a più file, troncamento a 4 000 voci; clic → riga del file. Prima l'anteprima riusava l'elenco dei simboli (solo sezioni, con un filtro «Filtra funzioni…» fuori posto). (4) Corretti in prova: con la sola anteprima aperta la struttura non seguiva le modifiche (il ricalcolo dopo la pausa guardava solo il pannello laterale: ora `outline_visible()`); dopo un clic nella struttura (anteprima o pannello laterale) la tastiera non tornava all'editor: nuovo `Editor::request_focus`, onorato dalla vista al primo evento. Verificato in Xvfb: selezione di un paragrafo di `shared-mime-info-spec.pdf` con riquadro, evidenziazione e appunti con le tre righe esatte; barra con «Inverso» a capo e cliccabile; struttura con etichetta e figure, clic su «§ Tre» → riga 8, scrittura subito nell'editor, «§ Quattro» aggiunto all'albero mentre si scrive. Test `pdf_viewer_opens_in_a_tab_navigates_searches_and_reloads` (selezione: clic, trascinamento, testo, rettangoli, Ctrl+C, nuovo clic), `latex_structure::tests` (2) | |
| 2026-12-14 | D-01 **cronologia dei campi e pannello fluttuante trasparente** | ✅ | Chiude il 🟡 del 2026-12-12. (1) Cronologia come le `QComboBox` modificabili di `ui/find_replace.py`: accanto a ogni campo Cerca e Sostituisci delle quattro schede c'è «▾», che apre le voci recenti (la scelta riempie il campo e, con l'aggiornamento automatico, rifà la ricerca). Si registra a ogni Trova successivo/precedente, Segna tutto, Sostituisci/Sostituisci tutto, Trova nei file, Sostituisci nei file, Trova/Sostituisci nei documenti aperti. **Meglio di upstream**: la voce più recente in cima (Qt la aggiunge in fondo), niente doppioni né voci vuote, massimo 20, cronologia condivisa fra le schede (un termine cercato nel documento è pronto per la directory). Solo per la sessione, come upstream: le ricerche non finiscono su disco. (2) Pannello fluttuante e trasparente, come `_build_transparency_bar`: nuova barra in fondo con «Fluttuante» (al posto del distacco del dock di Qt: il pannello si stacca e resta sopra l'editor in alto a destra, 720 px) e «Trasparente» con il cursore dell'opacità 20–100 % (predefinita 70, mai sotto il 20 come upstream) e l'etichetta «70%»; trasparente solo fluttuante e con il mouse fuori, opaco appena il mouse entra (`enterEvent`/`leaveEvent` di upstream); i clic sulle zone vuote del pannello non arrivano all'editor sotto. Chiavi `find/floating`, `find/transparent_enabled`, `find/opacity` nello schema delle impostazioni; l'opacità si salva al rilascio del cursore, non a ogni pixel. Verificato in Xvfb: «gatto» poi «cane» → «▾» mostra cane, gatto; scelto «gatto» il campo e l'elenco (80 occorrenze) si aggiornano; «Fluttuante» stacca il pannello; «Trasparente» lascia vedere il testo sotto al 70 %, opaco col mouse sopra. Corretti in prova: il tooltip di «▾» copriva la tendina (tolto); con il PDF aperto ogni movimento del mouse invalidava la cache dei menu (ora `Pointer` della scheda PDF è fra i messaggi «flood»). Test `history_and_floating_transparent_panel` | |
| 2026-12-14 | P-03 **lettori legacy CBC/DES** | ✅ | Chiude il 🟡 del 2026-12-12. `oxi_crypto::legacy_cbc_decrypt` con `LegacyCbc::{Aes256, Aes128, TripleDes, Des}`, come `_aes_decrypt`/`_des_decrypt` di `plugins/encrypt_plugin.py`: AES base64(salt[16] ‖ iv[16] ‖ testo cifrato), 3DES/DES base64(salt[8] ‖ iv[8] ‖ testo cifrato), PKCS#7, PBKDF2-SHA256 a 100 000 iterazioni con chiave di 32/16/24/8 byte; il «DES» di upstream è `TripleDES(key * 3)`, cioè DES singolo (`des::Des`). Crate RustCrypto `aes` 0.8, `cbc` 0.1, `des` 0.8 (MIT/Apache-2.0). Il dialogo Decifra con «Formati legacy» elenca le otto voci nell'ordine di `_set_algorithms`. Solo lettura, come upstream (che non cifra più in questi formati). Blob troppo corti o di lunghezza non multipla del blocco → «Invalid encryption envelope», password sbagliata → errore e testo intatto, mai un panico. Vettori nuovi in `fixtures/ui/npq_crypto_vectors.json` generati da `tools/npq_crypto_vectors.py` con la vera `cryptography` (i vettori già presenti non cambiano) e **decifrati anche dalle funzioni di upstream** sul 134. Verificato in Xvfb: blob 3DES selezionato, Ctrl+Shift+W, «Formati legacy», «Legacy 3DES-CBC», password → «Testo decifrato con Legacy 3DES-CBC» e il testo con accenti ed euro. Test `matches_notepadpq_vectors_from_python_cryptography` (i quattro formati, password sbagliata, formato sbagliato, blob corto), `crypto_dialog_round_trips_the_whole_document` (3DES dal dialogo) | |
| 2026-12-14 | A-04 **`main.rs` spezzato (fase 1)** | ✅ | [ADR 0018](docs/adr/0018-spezzare-main-rs.md): spostamento senza riscritture, con uno script sui blocchi di primo livello e il compilatore come verifica. `main.rs` passa da 29 131 a circa 8 700 righe. In `crates/oxi-desktop/src/app/` ci sono 27 file: 14 di viste e funzioni (layout, pannelli, schede, stato, canvas, stili, dialoghi, dialoghi degli strumenti, Preferenze, anteprima, LSP, terminale, compilazione, `run_action`), 7 blocchi `impl State` per argomento e 6 gruppi di rami di `update_inner` (`X_handles` + `X`). L'unico cambio al testo è `pub(crate)`. Nuovo test `update_groups_declare_exactly_their_messages`: rami e `matches!` coincidono e i gruppi sono disgiunti, perché il `match` non è più controllato come esaustivo. Fase 2 (un `Edit` per area, come `find_dock` e `pdf_tab`) area per area | |
| 2026-12-14 | T-01 **interfaccia multilingua** | ✅ | [ADR 0019](docs/adr/0019-interfaccia-tradotta-per-testo-italiano.md). Prima solo menu e tooltip erano tradotti: dialoghi, pannelli, pulsanti e barra di stato restavano in italiano, e le Preferenze lo dicevano. Ora `text()` e `text_input()` della radice passano da `i18n::tr`, insieme a caselle, `radio` e scelte delle Preferenze. La traduzione va per testo italiano: esatto, oppure per modello con segnaposto, con i valori annidati tradotti un livello sotto. Le fonti sono le tabelle di upstream (vincono le chiavi di pulsanti e dialoghi: «Annulla» → «Cancel») e la nuova `assets/i18n/ui.en.yaml`, con 1 770 testi di OxiPad. Lingua per thread, aggiornata a ogni `update`. In italiano costo zero; nelle altre lingue 77 ns per testo, con una memoria di 2 048 voci (10 000 traduzioni in 0,77 ms, contro 25,7 ms senza). Corretti in `en.yaml` «Undo»→«Cancel» (3 chiavi), «Lines»→«Rows» e un tooltip vuoto, confrontando con `en.json` di upstream. Nuovo `tools/i18n_check.py` per i testi senza traduzione. Verificato in Xvfb: Preferenze, Trova/Sostituisci, Decifra, stato e orologio in inglese; in tedesco i testi di upstream sono tedeschi e quelli solo OxiPad inglesi. Test: `interface_texts_follow_the_language`, `ui_table_keeps_every_placeholder`, `templates_split_on_their_literals`, `translation_is_cheap`. Resta: tabelle OxiPad per de/es/fr/pl e le `pick_list` con `Display` proprio | |
| 2026-12-14 | T-01 correzione: **testi vuoti** | ✅ | Trovato a vista subito dopo il commit precedente. `tooltip.preview_synctex_continuous` era vuoto in `it.yaml` (e in de/es/fr/pl/ru/zh/hi). Dopo averlo riempito in `en.yaml`, la stringa vuota si traduceva in «SyncTeX active…» in ogni colonna di scorciatoie vuota e nella barra di stato. Ora `tr` non traduce testi vuoti o di soli spazi, e gli indici per valore saltano i valori vuoti. Il tooltip è stato ripreso da upstream in it/de/es/fr/pl, mentre in ru/zh/hi la riga vuota è tolta e vale la riserva inglese. Test nuovo `no_table_has_empty_values`; `interface_texts_follow_the_language` controlla `tr("")`. Verificato in Xvfb: menu Documento in inglese senza testo spurio | |
| 2026-12-14 | T-01 **tendine tradotte** | ✅ | Le `pick_list` mostrano il `Display` dei loro tipi, che non passava da `tr`. Il nuovo `i18n::Tr<T>` traduce il `Display` dei tipi di libreria (`oxi_rest::Auth` e `Body`, `oxi_search::pq::Mode` e `FilterMode`), che restano senza dipendenza dall'i18n del desktop; il valore scelto torna non tradotto. I `Display` del desktop (azioni AI, spazi del Confronto, sorgenti di Confronto e Foglio) chiamano `tr`. Test: `Tr(Auth::None)` → «None», `Tr(Body::Text)` → «Free text» | |
| 2026-12-14 | T-01 **collaudo a vista in inglese** | ✅ | `visual_tests::preferences_are_drawn_in_english`: con `i18n/language = "en"` il simulatore iced trova «Font size», «Line numbers», «Enable Vim mode», «Cancel» e «Apply», e nessuna delle etichette italiane. Le scelte delle `pick_list` non sono widget `text` e il simulatore non le vede: «Automatic» è verificato in Xvfb | |
| 2026-12-14 | A-03 **pila dei dialoghi modali** | ✅ | [ADR 0020](docs/adr/0020-pila-dei-dialoghi-modali.md). `app/modals.rs`: `enum Modal` (51 dialoghi) con tre `match` esaustivi: aperto, chiusura come «Annulla», disegno. `State::modal_order` ricorda l'ordine di apertura (`sync_modals` dopo ogni messaggio). Prima Esc chiudeva **tutti** i dialoghi aperti con una macro, più una dozzina di casi sparsi; ora chiude solo quello in cima, e la tastiera torna all'editor solo se sotto non ne resta un altro. La `view` disegna i dialoghi in ordine di apertura, non più in un ordine fisso. `dialog_open()` passa da 51 `\|\|` a `Modal::ALL`. Corretti di passaggio: Esc non chiudeva i 4 dialoghi di Git né la risposta AI della compilazione. Test `escape_closes_only_the_top_dialog`, `every_modal_is_listed_once`; 1008 test verdi su entrambe le macchine | |
| 2026-12-14 | T-01 **tabelle de/es/fr/pl** | ✅ | Nuove `assets/i18n/ui.de.yaml`, `ui.es.yaml`, `ui.fr.yaml` e `ui.pl.yaml`, con 2 573 voci ciascuna: le 1 774 di `ui.en.yaml`, 564 testi che upstream lascia in inglese in queste lingue 234 rimasti in inglese o in italiano in tutte le tabelle (Git, pipeline, descrizioni delle Preferenze, accenti LaTeX) e «Word wrap», etichetta inglese anche nell'italiano di upstream. Ordine delle fonti: traduzioni vere di upstream, tabella OxiPad della lingua, `ui.en.yaml`, e per ultime le voci upstream identiche all'inglese. Con più chiavi upstream per lo stesso testo italiano, vince quella tradotta davvero; nei menu vengono prima le chiavi `menu.`/`action.`. Prima il menu francese diceva «Text», perché la prima chiave in ordine lessicale era rimasta in inglese. `ui.en.yaml` ha 30 voci nuove, che upstream lasciava in italiano anche in inglese («Aumenta rientro», «Ruota vista divisa», accenti LaTeX). Verificato in Xvfb in francese: menu (Fichier, Édition, Texte…), Preferenze («Retour à la ligne automatique», «Minicarte»), Trova/Sostituisci («Actualiser les résultats automatiquement») e barra di stato. Test: `interface_texts_follow_the_language` (de/es/fr/pl/ru), `menu_titles_prefer_translated_keys`, `ui_table_keeps_every_placeholder` su tutte le tabelle | |
| 2026-12-14 | A-04 **fase 2: nove dialoghi in `utilities/`** | ✅ | [ADR 0018](docs/adr/0018-spezzare-main-rs.md). Selettore colore, tester regex, convertitore numerico, Lorem, convertitore di testo, statistiche di colonna, editor delle scorciatoie, Cifra/Decifra e Ordina righe sono moduli con stato, `Edit`, `update` e `view` propri. 59 varianti di `Msg` diventano 9, e il `match` di ogni dialogo torna esaustivo per il compilatore. Spostamento fatto da uno script, senza riscritture: `main.rs` passa da 8 718 a 8 103 righe, `app/tool_dialogs.rs` e `app/dialogs.rs` si accorciano. 1 009 test verdi, solo in locale (il PC 134 esce dalla rete); clippy pulito | |
| 2026-12-14 | A-04 **fase 2: Preferenze** | ✅ | `utilities/preferences.rs`: la vista, `cancel_preferences` e 26 varianti `Settings*` diventano `Msg::Preferences(preferences::Edit)`, con `update` esaustivo. `SettingsLeftWidth` (barra laterale) resta nella radice. In `app/settings_dialog.rs` restano le righe condivise dagli altri dialoghi e i Profili. Il test di parità `preferences_controls_match_notepadpq` legge il nuovo file. 1 009 test verdi in locale | |
| 2026-12-14 | A-05 **registro unico dei comandi** | ✅ | [ADR 0021](docs/adr/0021-registro-unico-dei-comandi.md). `registry.rs` indicizza per azione le voci dei menu: etichetta, percorso, scorciatoia effettiva, icona e stato. Barra principale, barra LaTeX/Markdown, menu contestuali, palette e «Personalizza barra» leggono da lì. Effetti: suggerimenti della barra con la scorciatoia vera (anche dopo un override, prima «Salva (Ctrl+S)» era scritto a mano); pulsanti spenti quando la voce di menu è disabilitata (es. Salva e Stampa senza documenti); scorciatoie nei menu contestuali (Taglia Ctrl+X…); icone nella palette. Corretto: in una lingua diversa dall'italiano i pulsanti salvati con chiave upstream o percorso sparivano dalla barra (chiavi cercate sui percorsi tradotti). Corretto anche un bug più vecchio, trovato a vista: Esc catturato da un campo di testo non arrivava, e palette, «Vai alla riga» e dialoghi chiedevano due Esc (`Msg::EscapeCaptured`). Prestazioni: `commands()` e registro si ricostruiscono solo quando cambiano contesto dei menu o lingua; per ciclo 40 µs invece di 0,67 ms per ridisegno (catalogo) più 0,16 ms di `menu::commands`. Verificato in Xvfb in francese. Test: 5 in `registry.rs` e `escape_closes_the_command_palette` | |

**Sessione 2026-12-12 (pomeriggio/sera):** chiusi in questo giro F-09 senza pandoc, G-06 PDF Markdown impaginato, D-12 caselle numeriche, P-02 formatter, P-03 cifra/decifra, E-07 tooltip LaTeX, E-08 aiuto contestuale F1, scrollbar dell'editor, barra di stato/orologio, P-08 commit/push/pull/stash, F-05 schede Build, P-11 visualizzatore PDF, nomi/icone del menu Plugin, LanguageTool e «Apri foglio…». Confronto visivo reale in §5.

Test (profilo `fast`, fine sessione 2026-12-12): `oxi-desktop` **286 passati**, `oxi-editor` **112**, `oxi-build` **60**, `oxi-pdf` **15**, `oxi-plugin` **40**, `oxi-crypto` **7**; `cargo fmt --all -- --check` e clippy `-D warnings` verdi sui crate toccati. Il collaudo `every_menu_item_works` esegue 625 voci (20 saltate per programmi mancanti).

Scostamenti voluti: i titoli Markdown sono colorati col token `Heading` del tema (NotePadPQ li lascia al colore base), per leggibilità; le scorciatoie doppie Ctrl+Shift+E/W sono risolte sul contesto (selezione attiva → cifra/decifra, altrimenti file browser/chiudi tutto); il visualizzatore PDF è una finestra modale invece di una scheda.

Scostamenti voluti nelle barre: la «Linea orizzontale» non cancella il testo della riga (upstream sì); «Riga sopra» sull'intestazione Markdown inserisce dopo il separatore invece di rompere la tabella.

Scelte prese strada facendo (dimmi se non ti vanno): le scorciatoie personalizzate salvate sono indicizzate per etichetta, quindi quelle assegnate alle voci rinominate vanno rifatte; «Aiuto contestuale» ora risulta mancante (prima era fatta coincidere con l'hover LSP); «Lista degli include» resta senza scorciatoia perché Ctrl+Shift+I è «Aumenta indentazione» (DEC-4).

## 0. Verdetto

> Questa sezione e le §1–§3 fotografano l'analisi iniziale del 2026-12-12 mattina e non vengono riscritte: lo stato corrente è nel registro «Avanzamento» qui sopra e nell'appendice, aggiornata voce per voce. Riverifica del 2026-12-13: menu (ordine, etichette, scorciatoie) ora confrontati per intero col riferimento vivo da `menubar_order_and_shortcuts_match_the_live_reference`.

**La parità non c'è, e la distanza è grande.** Lo scheletro è buono: quasi tutte le voci di menu esistono, i kernel di testo sono solidi, i 182 test di `oxi-desktop` passano. Ma:

- molte funzioni dichiarate «chiuse» sono versioni ridotte (un campo di testo al posto di un dialogo, un elenco al posto di un pannello);
- ~~159 delle 190 voci di menu con icona non l'avevano~~ (risolto, G-01);
- gran parte dei plugin è una bozza testuale;
- ci sono difetti visibili al primo avvio che nessun test può vedere (la prima voce di **ogni** menu è coperta).

| Menu (albero vivo di NotePadPQ, senza Finestre) | Voci |
|---|---|
| Voci confrontate | 540 |
| Mancanti | 23 |
| Presenti ma parziali | 40 |
| Presenti ma coperte o sostanzialmente rotte | 1 |
| Allineate e verificate | 0 |
| Non applicabili o fuori ambito | 8 |
| **Collegate ma non verificate da me nel comportamento** | 468 |

L'ultima riga è importante: «la voce esiste» non significa «fa la stessa cosa». I conteggi esatti per menu sono nelle intestazioni dell'appendice. Da questa sessione le **barre** e i **menu contestuali** sono confrontati con la finestra viva (A-01 ✅): le loro divergenze non sono più «non verificate», sono test.

## 1. Come ho verificato

- Ho eseguito **entrambi** i programmi sotto Xvfb, con configurazioni isolate, e li ho fotografati affiancati.
- Ho estratto l'albero dei menu dalla finestra viva di NotePadPQ, **con i plugin caricati**.
- Ho letto il codice di OxiPad per le voci dubbie.
- `cargo test --profile fast -p oxi-desktop`: **182 passati, 0 falliti** (misura del 2026-12-12 mattina; dopo il lavoro di questa sessione: `oxi-desktop` 270, workspace 851, 0 falliti). Non ho eseguito i test dell'intero workspace né clippy in quella prima misura.
- Non ho modificato codice in nessuno dei due repository.

Limiti: non ho provato una per una le voci marcate `NV`; non ho provato LSP, IME, compilazioni lunghe, né un desktop reale con window manager.

## 2. Perché la misura precedente era sbagliata

1. **Il riferimento era incompleto.** `fixtures/ui/menubar.json` è stato esportato senza plugin e senza l'inizializzazione differita: 494 voci contro le 542 vive. Il menu Plugin vi contiene solo «Plugin Manager…». Il «460/464» di `parita-funzionale.md` è calcolato su quella base.
2. **I test invocano azioni, non guardano.** `every_menu_item_works` passa anche se la voce è invisibile, senza icona, o apre un prompt dove upstream ha un dialogo completo.
3. **Il criterio di «chiuso» era «c'è un comportamento»**, non «è uguale a upstream».

Voci assenti sia da `menubar.json` sia da `parity.tsv` (ora tutte presenti in `npq_menu.tsv`, esportato dalla finestra viva): File › Cronologia locale; Cerca › Ricerca incrementale, Evidenziazione automatica parola, Evidenzia in 5 colori, Rimuovi tutti i mark; Visualizza › Lista delle funzioni, Lista degli include, Struttura JSON/XML; Strumenti › Format Document, Format Selection, Preferenze Formatter, Cifra/Decifra; e quasi tutto il menu Plugin (AI, Cronologia appunti, Confronta e unisci, Database, FTP/SFTP/SMB, Git, Hex, LanguageTool, PDF, REST, Rich Text, Cerca PQ, Foglio di calcolo, Ricerca Web).

## 3. Verifica di `docs/parita-funzionale.md`

Legenda: **Confermato** = l'ho visto funzionare o il codice non lascia dubbi · **Parziale** = esiste ma non è pari · **Falso** = l'affermazione non regge · **Non verificato**.

| # | Dichiarato | Esito | Cosa c'è davvero |
|---|---|---|---|
| U1 | Anteprima di stampa | **Parziale** | Genera un PDF nel pannello. Upstream apre un dialogo di anteprima di stampa navigabile |
| U2 | Imposta pagina | **Parziale** | Formato, orientamento, margini. Mancano unità, pagine per foglio, ordine, anteprima. Esc non chiude |
| U3 | Stampa | **Parziale** | Conferma + `lpr`. Upstream: preset, intestazione e piè a 3 campi con token, separatori, font, poi dialogo stampante |
| U4 | Esporta come | **Falso nella sostanza** | DOCX e ODT scrivono un paragrafo semplice per riga: titoli, tabelle, formule, grassetti spariscono. Upstream converte con pandoc |
| U5 | Multicursore | **Non verificato** | Comandi coperti da test di `oxi-editor`. Manca però la selezione rettangolare col mouse, che upstream eredita da Scintilla |
| U6 | Struttura | **Confermato** (funziona) | Il pannello resta molto più povero di upstream (F-02) |
| U7 | Zoom PDF | **Non verificato** | Il PDF viene reso al 76%; non ho provato i pulsanti |
| U8 | Link PDF | **Non verificato** | |
| U9 | Icone nella barra linguaggio | **Falso** | `tool_face()` riusa un'icona solo se l'azione è anche nella barra principale: restano 2 icone (Compila, Anteprima). Tutto il resto è testo. Il test `shared_actions_reuse_main_toolbar_icons` certifica proprio questa lettura ridotta della richiesta |
| U10 | RAM anteprima PDF | **Non verificato** | Misure dichiarate non ripetute |
| U11 | Markdown grande | **Parziale** | La RAM è risolta togliendo la funzione: oltre 600 righe non c'è più anteprima renderizzata, solo sorgente colorato |
| U12 | Tester regex | **Parziale** | Funzioni presenti; upstream ha schede «Testo di test» / «Match e gruppi» e riferimento sintassi a lato. Layout non confrontato |
| U13 | Strumenti a parità | **Falso** | Mancano Format Document/Selection/Preferenze e Cifra/Decifra, che stanno in quel menu; nessuna voce ha l'icona; revisione ortografica e Column editor (menu Documento/Testo) sono bozze |
| §B | Menu contestuali «completi» | **Falso** per la scheda | Il menu contestuale della scheda è disegnato dentro lo `stack!` della barra schede e viene tagliato: **invisibile**. Quello dell'editor è un elenco di pulsanti senza sottomenu |
| §B | «634+ voci eseguite con effetti verificati» | **Parziale** | Vero come test di azioni; non copre resa grafica |
| §B | Personalizza toolbar | **Parziale** | Lista unica; catalogo statico, senza le azioni dei plugin |
| §B | Menu 460/464 | **Falso** | Base incompleta (§2) |
| §D | Sessioni, Confronta, Convertitore, Lorem, Converti testo, Scorciatoie | **Non verificato** nel comportamento | Il codice c'è; il confronto va rifatto a vista, dialogo per dialogo |

`docs/status.md` dice anche che TeX Live non è disponibile: su questa macchina `pdflatex`, `latexmk` e `texlab` ci sono, quindi i test che li saltano vanno riattivati.

## 4. Difetti confermati (da correggere per primi)

| ID | Difetto | Dove | Correzione suggerita |
|---|---|---|---|
| X-1 ✅ | La prima voce di ogni menu (Nuovo, Annulla, Grassetto, Esegui…) è coperta dal tooltip del titolo | `menu_view.rs` ~204 (`tooltip_for_title`) | Nessun tooltip mentre il menu è aperto |
| X-2 ✅ | Esc non chiude Stampa e Imposta pagina; i dialoghi aperti dopo finiscono **sotto** | `main.rs` (gestione Esc ~8085–8400) | Pila di modali `Vec<Modal>` (A-03) |
| X-3 ✅ | Menu contestuale della scheda invisibile | `tabs_view`, `main.rs` ~17294 | Disegnare l'overlay alla radice della finestra |
| X-4 ✅ | `.tex` senza PDF: l'anteprima mostra il sorgente e «renderer in arrivo» | `main.rs` ~17204 | Albero struttura LaTeX come upstream (F-01) |
| X-5 ✅ | Il plugin Git dice che «add/commit/push sono nel pannello Git»: commit e push non esistono | `oxi-plugin/src/builtin.rs` | Correggere il testo subito, poi P-08 |
| X-6 ✅ | Markdown oltre 600 righe: niente anteprima renderizzata | `markdown_source_editor` | Anteprima a parti che segue il cursore (2026-12-13) |
| X-7 ✅ | Export DOCX/ODT perde tutta la struttura | `main.rs` ~13097–13195 | F-09: pandoc o ripiego Rust da `pulldown-cmark`, verificato con LibreOffice |
| X-8 ✅ | La vista divisa si apriva da sola: le zone di drop coprivano la barra delle schede, quindi ogni trascinamento di tab finiva nel bordo superiore | `tab_edge_overlay`, `main.rs` | Zona di drop sotto le schede (`toolbars::editor_top`) e soglia di trascinamento; test `clicking_a_tab_does_not_open_the_split_view`, `split_drop_zones_start_below_the_tab_strip` |
| X-9 ✅ | I prompt dei menu erano riquadri anonimi: bordo da 1 px, nessuna intestazione, centratura sull'area sbagliata | `overlay_style`, `prompt_overlay`, `chooser_overlay` | `modal_layer`: sfondo attenuato, bordo 2 px, titolo con ×, centratura sulla finestra; test `prompt_dialog_is_centered_in_the_window` |
| X-10 ✅ | Due esportazioni nello stesso processo si cancellavano il file temporaneo di pandoc (test ODT instabile) | `oxi-build/src/export.rs` | Nome unico per chiamata |

![Prima voce coperta](docs/claude-oxipad-img/menu-prima-voce-coperta.png)

## 5. Parità grafica

![Finestra: a sinistra NotePadPQ, a destra OxiPad](docs/claude-oxipad-img/finestra.png)

Confronto reale del 2026-12-12 sotto Xvfb, stesso `/tmp/collaudo.md`: **sopra NotePadPQ 2.3.2, sotto OxiPad**. Barre di scorrimento, separatori della barra di stato e giorno capitalizzato sono stati allineati in questa sessione.

![Confronto reale NotePadPQ/OxiPad](docs/claude-oxipad-img/confronto-2026-12-12.png)

![Barre del linguaggio](docs/claude-oxipad-img/barre-linguaggio.png)

![Menu Testo e Strumenti](docs/claude-oxipad-img/menu-icone.png)

### G-01 Icone (causa di gran parte dell'«aspetto diverso»)

Oggi: PNG 24 px pre-rasterizzati, non colorati dal tema; 31 chiavi usate nei menu.
Fare: abilitare la feature `svg` di iced, incorporare gli SVG lucide di `assets/icons/lucide` con `include_bytes!` e colorarli con `svg::Style { color }` dal tema. Un solo `enum Icon`, usato da menu, toolbar, contestuali, pannelli. La mappa di riferimento è `_ICON_MAP` in `ui/main_window.py` (212 voci) e `_MD_ICON_FILES` in `ui/language_toolbar.py`.
Garanzia Rust: ogni voce dichiara `icon: Icon` (con `Icon::None` esplicito): dimenticarla è un errore di compilazione.

### G-02 Menu
Icona per tutte le 190 voci che l'hanno upstream (appendice, colonna Icona); sottomenu identici (es. Nuovo da modello › LaTeX › article/beamer/report); «Compila/Esegui» al posto di «Compila»; righe alte come upstream (~27 px contro ~25).

### G-03 Editor
Upstream: interlinea ~20 px, riga corrente evidenziata, scrollbar visibili, guide di indentazione, margine piega marcato. OxiPad: interlinea ~14 px, nessuna riga corrente visibile, niente scrollbar, niente guide. Allineare font predefinito, interlinea e colori prendendoli dai temi upstream.

### G-04 Schede
Chiusura × dentro la scheda, riordino col trascinamento, chiusura col tasto centrale, tooltip col percorso, indicatore di modifica come upstream.

### G-05 Barra LaTeX, pulsante per pulsante

| Upstream | OxiPad oggi | Da fare |
|---|---|---|
| Sezione (split, 14 voci) | presente | verificare le 14 voci |
| Dimensione (split, 10) | presente | mostrare il valore corrente |
| **B I S** con icone | B I **U** testuali | S al posto di U, icone |
| Σ (inline, `\[\]`, equation, align, gather) | `$x$` testo | icona |
| Immagine: dialogo + `\usepackage{graphicx}` | «Img» avvolge testo | dialogo immagine |
| Tabella: griglia rapida, righe/colonne ± | scheletri fissi | griglia + operazioni |
| Allinea tabella | **manca** | aggiungere |
| Ambiente (split, con «Personalizzato…») | senza personalizzato | aggiungere |
| label, ref, footnote con richiesta argomento | testo fisso | prompt + icone |
| Cita/Bib: cite, citet, citep, nocite*, bibliography, style con dialoghi | ridotto | completare |
| Compila, Esegui, Stop | solo Compila | aggiungere Esegui e Stop |
| Anteprima, Struttura (spuntabile), Conteggio parole | Anteprima, «SyncTeX» | aggiungere; spostare SyncTeX |

### G-06 Barra Markdown

Upstream ha **solo icone**: H1 H2 H3 │ B I U S │ citazione, codice, blocco │ elenco, numerato, task, linea │ tabella▾ (griglia, righe/colonne), link, immagine │ TOC, mermaid▾ (modelli + validazione), wikilink, backlink │ allinea L C R │ allinea tabella │ esporta PDF, esporta HTML │ anteprima, struttura, conteggio parole.

OxiPad è tutta testuale e manca di TOC, mermaid, wikilink, backlink, allinea tabella, export PDF/HTML, struttura. Anche il comportamento è diverso: oggi è un semplice avvolgimento (`Action::Wrap`). Serve: titolo che sostituisce o toglie il livello esistente; elenco/citazione applicati a tutte le righe selezionate (numerazione compresa); dialogo link (URL + testo); dialogo immagine (alt, larghezza, altezza, percorso relativo).

### G-07 Barra principale
Ordine già uguale. Restano: icone da tema (G-01), icone nella finestra «Personalizza», catalogo completo generato dal registro comandi.

### G-08 Menu contestuali
Aspetto da menu (non pulsanti incorniciati), sottomenu: «Chiedi all'AI» (7 voci), «Cerca su…» (Wikipedia, Google, StackOverflow, Reddit, DuckDuckGo, GitHub), texdoc/CTAN sui comandi LaTeX. Stesso componente dei menu principali.

Verificato sul riferimento vivo (`fixtures/ui/npq_context.tsv`, 91 voci): upstream **non usa icone** nei contestuali e nei popup delle barre, quindi OxiPad ora le mostra solo nelle tendine della menubar; tolte le voci solo-OxiPad «Segna con colore»/«Rimuovi tutti i mark» e «Fissa nei recenti»; etichette allineate («Chiudi tutto», «Copia percorso file», «Apri directory contenente»). Test `context_menus_match_the_live_reference`.

### G-09 Barra di stato
Upstream: messaggio a sinistra (4 s), poi `sola lettura | INS | vim | zoom | LF | UTF-8 | lexer | obiettivo | selezione | Riga 1, Col 1 | RAM app / usata / totale | CPU app / sistema`. OxiPad aveva «Ready» in inglese, niente INS né LF, e il clic sul linguaggio scorreva i linguaggi. (Correzione: in upstream i campi **non** sono cliccabili, contrariamente a quanto scritto nella prima stesura.)

### G-10 Disposizione dei pannelli
Upstream parte con i dock chiusi e separati. OxiPad parte con una colonna a 7 schede su 3 righe. Serve un sistema a dock (`pane_grid` di iced): posizione, visibilità e dimensione per pannello, persistite.

## 6. Dialoghi

![Column editor e revisione ortografica](docs/claude-oxipad-img/dialoghi.png)

Aspetto comune: ogni modale passa da `overlay_style` (bordo 2 px, raggio 10) e, per prompt e chooser, da `modal_layer` (sfondo attenuato, titolo con ×, centratura sulla finestra): i dialoghi non sono più riquadri anonimi. Restano da rifare, dialogo per dialogo, i contenuti elencati qui sotto.

| ID | Dialogo | Cosa manca in OxiPad | Riferimento |
|---|---|---|---|
| D-01 ✅ | Trova/Sostituisci | Dock a 4 schede (Cerca, Sostituisci, Nella directory, Documenti aperti), tabella Riga/Testo, ricerca intelligente, aggiornamento automatico, Segna tutto, Trova tutto, cronologie, trasparenza | `ui/search_results.py`, `ui/find_replace*` |
| D-02 | Preferenze | Dimensione fissa, OK/Annulla/Applica; scheda «Autocompletamento», «Compilazione»; «Clic nel PDF → sorgente», «Riesegui LaTeX se servono più passaggi», gruppo tiling/drag sui bordi | `ui/preferences.py` |
| D-03 | Revisione ortografica | Lingua, contesto, suggerimenti, Ignora/Ignora tutto, Sostituisci/tutto, Aggiungi al dizionario | finestra fotografata |
| D-05 ✅ | Gestione plugin | Tabella nome/versione/abilitato, dettagli, Abilita/Disabilita, apri cartella | `ui/plugin_manager.py` |
| D-07 | Imposta pagina | Unità, pagine per foglio, ordine, margini personalizzati, anteprima | |
| D-08 | Stampa | Preset, intestazione/piè (3 campi), token `{file} {path} {date} {time} {page} {pages}`, separatori, font; scelta stampante, copie, intervallo | |
| D-09 | Anteprima/Genera PDF | Impaginazione con syntax highlighting, anteprima navigabile | |
| D-10 | Column editor | Numeri/Testo, inizio, incremento, formato, padding, prefisso, suffisso, anteprima 5 righe | finestra fotografata |
| D-11 | Personalizza toolbar | Due liste Disponibili/Correnti | |
| D-12 | Prompt testuali | Sostituire con dialoghi veri | `PromptKind`, `main.rs` ~1130 |

Per D-12, i casi ridotti a un campo di testo: rimuovi ogni N-esima, macro N volte, salva macro, salva sessione, famiglia font (serve un selettore), zoom anteprima, obiettivo di scrittura, avvolgi in ambiente, rinomina LSP, larghezza indentazione, column editor, a capo righe, trova nei documenti aperti, campo BibTeX, comando terminale, visualizzatore esterno, cartella autobackup, cartelle CWL, aggiornamento (bisogna digitare «INSTALLA»), nuovo/rinomina file, nome immagine incollata, nuovo ramo git.

Suggerimento tecnico: un piccolo costruttore di moduli (`Form { fields: Vec<Field>, preview: Option<fn(&Values) -> Element> }`) copre quasi tutti questi casi senza scrivere venti dialoghi a mano.

## 7. Pannelli e viste

| ID | Pannello | Mancanze |
|---|---|---|
| F-01 ✅ | Anteprima | Struttura LaTeX quando non c'è PDF; Markdown grande renderizzato a blocchi visibili; **selezione di testo nel PDF** (serve la posizione dei glifi); controllare la barra contro `↺ ▶ ↕ ◀ ▶ − + 1:1 % ↔ ⛶ ✂ 🔗 ⇄ ↩ ⌖ ↗` e i riquadri di ritaglio | Fatto il 2026-12-14: selezione PDF, «Inverso»/«Link» in barra, `latex_structure.rs` |
| F-02 | Struttura / Function List | Filtro, ordinamento, aggiorna, numeri di riga; preset: ne ha 7 (bash, c/c++, go, js, markdown, python, rust), upstream anche C#, CSS/SCSS/LESS, HTML, Java, Kotlin, LaTeX e altri. Portare tutti i preset di upstream come dati |
| F-03 | Include list | Scelta cartella, pulisci, filtro |
| F-04 ✅ | Terminale | Emulatore vero (`alacritty_terminal` + `portable-pty`), unificato nel pannello Build (2026-12-13, ADR-0016) |
| F-05 ✅ | Pannello compilazione | Pari con upstream (2026-12-13): Profilo/Override, Stop, Pulisci, ▲▼, «Analizza log con AI», Terminale, riga di stato; Task con comando libero, Stop, PTY e input al processo |
| F-06 | Ricerca incrementale | Barra dedicata (Ctrl+Shift+F2) |
| F-07 | File browser | Albero con colonne, Home, apri cartella, cartella superiore, blocca/segui file |
| F-08 | Progetto | Nuovo, Apri, Salva, +File, +Gruppo, Rimuovi; compatibilità col formato upstream |
| F-09 | Esporta | Come upstream: pandoc (md/html/rst/tex/org/textile → DOCX/ODT/HTML/TeX) con indicatore e Annulla. Senza pandoc: `docx-rs` + writer ODT che traducono l'AST di `pulldown-cmark` (copre solo Markdown) |
| F-10 | Struttura JSON/XML | Albero virtualizzato, modifica valori, formattazione, salto alla riga |
| F-11 | Cronologia locale | Istantanee a ogni salvataggio (indirizzate per hash, con limite di spazio), elenco, diff, ripristino |

## 8. Comportamento dell'editor

| ID | Mancanza | Nota tecnica |
|---|---|---|
| E-01 | Evidenziazione automatica della parola | Solo sulle righe visibili: costo indipendente dalla dimensione del file |
| E-02 | Selezione rettangolare (Alt+trascina) e spazio virtuale | Nel modello multicursore esistente |
| E-03 ✅ | Clic centrale, trascinamento del testo selezionato | Fatto il 2026-12-13 (selezione primaria, sposta/copia in un passo di annullamento) |
| E-04 | Guide di indentazione, riga corrente, scrollbar | G-03 |
| E-05 | Sincronizzazione `\begin{…}`/`\end{…}` rinominando | `_on_cursor_env_rename` |
| E-06 | Ortografia che ignora comandi e argomenti LaTeX | Sul file di prova OxiPad segnala 13 parole (`documentclass`, `begin`, `ref`…), upstream 1. Filtrare sui token del lexer. Valutare un correttore in Rust (`zspell`; verificare i dizionari italiani) invece di `hunspell` esterno |
| E-07 ✅ | Tooltip al passaggio: comandi LaTeX | 339 comandi dalla tabella upstream (`fixtures/ui/npq_latex_tooltips.json`), firma/descrizione/pacchetto/esempio; il riquadro segue il puntatore. Restano da valutare i tooltip su immagini e formule |
| E-08 ✅ | Aiuto contestuale F1 | Dialogo con indice del manuale (titoli + grassetti), ricerca dalla selezione/parola sotto il cursore, apertura alla riga; l'hover LSP resta senza F1 |
| E-09 ✅ | Formula in linea al cursore (2.3.1) | Fatto il 2026-12-13 con `pdflatex` + hayro |
| E-10 | Istanza singola | Socket locale: aprire un secondo file deve riusare la finestra (l'ho cercata nel codice e non c'è) |
| E-11 | Trascinamento immagine in LaTeX/Markdown | `FileDropped` esiste; verificare il ramo immagini |

Da confrontare a vista, perché il codice esiste ma non l'ho provato: tabstop degli snippet, autocompletamento, calltip, segnalibri, piegatura, vista divisa, modalità dattilografo/scrittura, file grandi paginati, modifica esterna del file.

## 9. Plugin

In OxiPad i 15 plugin sono in un solo `builtin.rs` (circa 3300 righe): pulsanti e campi che restituiscono testo, in una colonna stretta, con i comandi elencati due volte. Upstream ha finestre e dock dedicati. **L'ABI dichiarativa (ADR-0012) non può esprimere tabelle, alberi, chat o griglie.** Proposta: i plugin di serie diventano moduli nativi (un crate ciascuno, dietro feature flag); l'ABI wasm resta per i plugin di terzi. Serve un ADR.

| ID | Plugin | Upstream (righe) | Da realizzare | Crate suggeriti |
|---|---|---|---|---|
| P-00 ✅ | Gestione plugin | 555 | D-05 | Fatto il 2026-12-13 |
| P-01 ✅ | AI | 3235 | Provider Anthropic, OpenAI, Gemini, DeepSeek, Ollama, llama.cpp; chat in dock con streaming; pensiero esteso; immagini e allegati; comandi slash; applica/diff; aggiorna modelli; voci contestuali | Fatto il 2026-12-13 (manca JetBrains AI) |
| P-02 | Formatter | 704 | black, ruff, prettier, clang-format, rustfmt, gofmt, latexindent, tex-fmt…; documento e selezione, al salvataggio, preferenze; voci in Strumenti | processi esterni con timeout |
| P-03 ✅ | Cifra/Decifra | 513 | Sottomenu in Strumenti, dialoghi password; **compatibilità del formato** con file cifrati da NotePadPQ (test incrociato) | RustCrypto (`aes-gcm`, `chacha20poly1305`, `argon2`), `zeroize` |
| P-04 ✅ | Cronologia appunti | 431 | Dock, ricerca, 50 elementi, persistenza cifrata | Fatto il 2026-12-13 |
| P-05 ✅ | Confronta e unisci | 1068 | 2 e 3 vie, modifica in linea, unione, sintassi | Fatto il 2026-12-13 (manca la colorazione della sintassi) |
| P-06 ✅ | Database | 3042 | SQLite, PostgreSQL, MySQL/MariaDB; connessioni salvate, albero schema, editor SQL, griglia, esporta | Fatto il 2026-12-13: crate `oxi-db` (`rusqlite` bundled, `postgres`, `mysql` rustls) + `db_tab.rs`; Oracle fuori ambito (ADR 0017) |
| P-07 ✅ | FTP/SFTP/SMB | 1470 | Profili, albero, apri in scheda, salva e ricarica sul server, rinomina/elimina/mkdir | Fatto il 2026-12-13: `oxi-remote` con `suppaftp` (rustls) e `russh` + `russh-sftp`; SMB con `gio mount` |
| P-08 ✅ | Git (SVN fuori ambito, ADR-0016) | 1477 | Git a pari (2026-12-13): schede Status/Log/Diff/Branch/Config, scelta dei file nel commit, scarta, credenziali, URL remoto | `gix` o il binario `git` (usato) |
| P-09 ✅ | Hex | 413 | Dock virtualizzato, ricerca | Fatto il 2026-12-13 |
| P-10 ✅ | LanguageTool | 869 | Attiva, sottolineature in editor, suggerimenti, impostazioni | Fatto il 2026-12-14: `oxi_plugin::languagetool` + `lt_panel.rs` |
| P-11 ✅ | PDF | 82 | Scheda dedicata come upstream (2026-12-13): miniature, segnalibri, continuo/pagina singola, zoom a 13 voci, ricerca, link, lente, stampa, apertura esterna, ricarica automatica. Restano `/PageLabels` e selezione testo | |
| P-12 ✅ | REST | 3336 | Raccolte, ambienti, autenticazioni, procedura guidata, importa cURL, runner, snippet, cronologia | Fatto il 2026-12-13: crate `oxi-rest` (ureq + rustls) + `rest_panel.rs`, scheda «REST» del pannello in basso |
| P-13 (fuori ambito) | Rich Text | 1321 | WYSIWYG, DOCX/ODT/RTF. Vedi decisione DEC-2 | |
| P-14 ✅ | Cerca PQ | 2084 | Documento (testo/regex/LIKE), file con glob, filtro, sostituzioni, F4 | Fatto il 2026-12-13: `oxi_search::pq` + `pq_panel.rs`, scheda «PQ» del pannello in basso |
| P-15 ✅ | Foglio di calcolo | 2610 | Formule, ordinamento anche multiplo, filtri, grafici, più fogli, salva XLSX/ODS/CSV, menu intestazioni, esporta md/tabularx/pdf, procedura CSV | Fatto il 2026-12-13: `sheet_tab.rs` + `oxi-spreadsheet::{formula,book,chart}`; `calamine`, `rust_xlsxwriter`, ODS scritto a mano |
| P-16 ✅ | Ricerca Web | 452 | Motori configurabili, pannello wiki | Fatto il 2026-12-13 |
| P-17 ✅ | Editor tabellare BibTeX (2.3.1) | 202 | Tabella con voci e campi, salvataggio mirato | Fatto il 2026-12-13: `oxi_bibtex::table` + `bib_editor.rs` |

Le licenze dei crate vanno controllate (`cargo deny`) prima di aggiungerli.

## 10. Novità 2.3.1 e traduzioni

Il documento di progetto punta alla 2.3.0, ma la versione che usi ora è la 2.3.1 (DEC-1). Novità da includere: selezione testo nel PDF, editor tabellare BibTeX, formula in linea, cronologia locale, trascinamento sezioni con menu su/giù, controlli SyncTeX avanti/indietro separati, ri-esecuzione automatica LaTeX, SVN (fuori ambito, ADR-0016), terminale unificato (fatto), preset latexindent/tex-fmt, indice paginato con checkpoint.

**i18n (T-01) — ✅ 2026-12-14, [ADR 0019](docs/adr/0019-interfaccia-tradotta-per-testo-italiano.md):** fatta con il testo italiano come chiave invece di `tr!` in compilazione (vedi l'ADR); interfaccia tutta in inglese, tedesco, spagnolo, francese e polacco con le tabelle `ui.{en,de,es,fr,pl}.yaml`; ru/zh/hi con i testi di upstream e l'inglese di riserva. Testo originale del piano: **i18n (T-01):** upstream traduce tutta l'interfaccia (2479 chiavi, it/en/de/es/fr/pl); OxiPad solo menu e tooltip. Fare: una funzione `tr!` controllata in compilazione (chiavi come `enum` generato da `assets/i18n/` in `build.rs`) e un test che fallisca per chiavi mancanti in una lingua. Va fatto **prima** di scrivere i nuovi dialoghi, altrimenti si traducono due volte.

## 11. Architettura: cosa serve per non ricadere nell'approssimazione

| ID | Intervento | Perché |
|---|---|---|
| A-01 ✅ | **Riferimento vero**: `tools/npq_export.py` avvia NotePadPQ con i plugin ed esporta menu, contestuali e toolbar in `fixtures/ui/` (`npq_menu.tsv`, `npq_context.tsv`, `npq_toolbars.tsv`). Tre test confrontano il modello di OxiPad con la fixture: voce, ordine, sottomenu, icona, scorciatoia | La mancanza diventa un test rosso, non un'opinione |
| A-02 | **Collaudo visivo**: scenari che aprono ogni menu, dialogo e pannello e salvano un'immagine (valutare `iced_test`, altrimenti Xvfb). Immagine di riferimento upstream accanto | X-1, X-2, X-3 sarebbero emersi subito |
| A-03 ✅ | **Pila di modali** `Vec<Modal>` con `enum Modal`: Esc e ordine di disegno gestiti in un solo punto, `match` esaustivo. **Fatto il 2026-12-14** ([ADR 0020](docs/adr/0020-pila-dei-dialoghi-modali.md)): `enum Modal` senza dati sopra i campi esistenti | Sostituisce decine di `Option`/`bool` nello `State` |
| A-04 🟡 | **Spezzare `main.rs`** (oltre 27.000 righe, 388 varianti di `Msg`) per funzione: `dialogs/`, `panels/`, `preview/`, `export/`, `print/`, ognuno con proprio `Msg`, `update`, `view`. Gradualmente, spostando senza riscrivere. **Fase 1 fatta il 2026-12-14** (ADR 0018); fase 2 avviata: 9 dialoghi e le Preferenze in `utilities/` | Compilazioni e revisioni gestibili |
| A-05 ✅ | **Registro comandi unico**: id, etichetta, icona, scorciatoia, condizione di abilitazione. Menu, toolbar, contestuali, palette e scorciatoie ne sono viste | Impossibile che un'icona o una voce compaia in un posto e non nell'altro |

### Misure misurate (2026-12-12, Xvfb, rendering software)

Stesso file, stessa macchina (Intel N97), NotePadPQ 2.3.2 dalla sorgente e OxiPad `fast`.
Metodo: avvio = tempo fino alla comparsa della finestra (5 prove, mediana);
RAM = `VmRSS` dopo 8-10 s; CPU = delta `utime+stime` su 20-30 s di inattività, un core.

| Misura | OxiPad | NotePadPQ | Esito |
|---|---|---|---|
| Avvio, documento piccolo | **121 ms** | 640 ms | ~5,3× più veloce |
| RAM, documento piccolo | **63 MB** | 186 MB | ~3× meno |
| RAM, `OBSSv2.tex` (3 MB) | **124 MB** | 252 MB | ~2× meno |
| CPU inattiva, piccolo | **0,37%** | 0,40% | leggermente meglio |
| CPU inattiva, 3 MB | **0,00%** | 0,20% | meglio |

Il tick adattivo è il compromesso: su file grandi RAM/CPU/orologio si aggiornano ogni
60 s invece che in tempo reale, per non ridisegnare la finestra (un tick costava
~0,2 s su 3 MB). I campi della barra di stato restano quelli di upstream.

### Prestazioni e garanzie da mantenere

- Niente I/O, processi o rete nel thread della UI: `Task` con annullamento e tempo massimo; risultati scartati se la revisione del documento è cambiata.
- Pannelli e liste lunghe sempre virtualizzati; lavoro sull'editor proporzionale alle righe visibili, non al file.
- Segreti nel portachiavi di sistema, `zeroize` per le password; niente percorsi o comandi costruiti per concatenazione di stringhe (argomenti separati ai processi).
- `#![forbid(unsafe_code)]` dove possibile, `cargo deny` per licenze e vulnerabilità, fuzz su decodifica, BibTeX, CSV, SyncTeX.
- Soglie di `docs/storico/requisiti.md` misurate in CI: avvio p50 < 80 ms, tasto→pixel p50 < 8 ms, RAM a vuoto < 35 MB. Nelle mie prove (Xvfb, rendering software, 2 schede) la barra di stato segnava 70–102 MB: non è la condizione di misura di P8, ma va misurata.
- Ogni crate di plugin dietro feature, per non pagare avvio e dimensione se non usato.

## 12. Piano di lavoro

**Definizione di «fatto»**, valida per ogni attività:

1. confronto affiancato con NotePadPQ, immagine allegata;
2. tutti i controlli, i predefiniti e le scorciatoie di upstream presenti, oppure differenza scritta qui e **approvata da te**;
3. test del comportamento, non solo dell'invocazione;
4. `cargo test --release --workspace`, `clippy -D warnings`, `fmt --check` verdi;
5. vietato scrivere «chiuso» per una versione ridotta: lo stato è «parziale».

| Fase | Contenuto | Esce quando | Peso |
|---|---|---|---|
| 0 | A-01 ✅, A-02 🟡, rifacimento della tabella di parità | La fixture ha 542 voci di menu, 154 di barre e 91 di contestuali; i test elencano le mancanze | M |
| 1 | X-1 … X-7 | Ogni difetto ha un test che prima falliva | S |
| 2 | A-03, A-05, G-01, costruttore di moduli, T-01 | Menu e toolbar generati dal registro, icone SVG | L |
| 3 | G-02 … G-10 | Finestra, menu e barre sovrapponibili a upstream | L |
| 4 | D-01 … D-12 | Nessun prompt testuale dove upstream ha un dialogo | L |
| 5 | E-01 … E-11 | | M |
| 6 | F-01 … F-11 | | XL |
| 7 | P-02, P-03, P-08, P-05 (uso quotidiano) | | XL |
| 8 | P-01, P-07, P-15, P-06, P-12, P-13 | Un piano separato per ciascuno | XXL |
| 9 | Restanti plugin, novità 2.3.1, passata finale sulle voci `NV` | Zero `NV`, zero `MANCA`, zero `PARZ` non approvati | L |

`A-04` procede insieme alle fasi 2–6: ogni area toccata viene estratta da `main.rs`.

Prima di eseguire una fase conviene scriverne il piano a passi (file, firme, test). Metterlo tutto qui oggi significherebbe inventare dettagli.

### Casi da non dimenticare

- File molto grandi o con righe lunghissime in ogni nuova funzione (cronologia, albero JSON, evidenziazione).
- Strumento esterno assente (pandoc, git, formatter, TeX): messaggio chiaro, mai silenzio.
- Documento modificato mentre un lavoro in background è in corso: il risultato non deve sovrascrivere.
- Server remoto che cade durante il salvataggio: nessuna perdita del contenuto locale.
- Configurazioni, sessioni, progetti e file cifrati di NotePadPQ: devono potersi importare.

## 13. Decisioni che spettano a te

| ID | Domanda | Il mio consiglio |
|---|---|---|
| DEC-1 ✅ **2.3.2** | Il bersaglio è 2.3.0 o 2.3.x? | 2.3.2 |
| DEC-2 ✅ **fuori ambito** | Rich Text: WYSIWYG con webview, sottoinsieme nativo, o fuori ambito? Upstream usa Jodit (JavaScript), in contrasto con ADR-0008 | Sottoinsieme nativo, dichiarato; webview solo se ti serve davvero |
| DEC-3 | Plugin di serie nativi invece che dichiarativi? | Sì, con ADR |
| DEC-4 | Upstream ha scorciatoie doppie (Ctrl+Shift+E, Ctrl+Alt+R, Ctrl+Alt+F, Ctrl+Shift+I): quale vince? | Scegliere caso per caso e rendere tutto rimappabile |
| DEC-5 | Strumenti esterni (pandoc, hunspell, git) o solo Rust? | Esterni dove upstream li usa, con ripiego Rust |
| DEC-6 | I plugin Python dell'utente di NotePadPQ non girano in OxiPad: si accetta? | Sì, ma va scritto |
| DEC-7 | Gli extra di OxiPad (menu Markdown, modelli Typst/Rust, breadcrumbs…) restano? | Sì, purché non sostituiscano nulla di upstream |

---

## Appendice: menu per menu, sottomenu per sottomenu

Ordine, etichette e scorciatoie sono quelli dell'albero vivo di NotePadPQ. «↳» indica il livello di sottomenu.

- **✅** allineata a upstream e verificata
- **BUG** presente ma coperta o sostanzialmente inutilizzabile
- **MANCA** assente
- **PARZ** presente, ridotta
- **NV** presente e collegata; comportamento **non** confrontato da me
- **OK** non applicabile o fuori ambito (motivo nella nota)
- Colonna **Icona**: `sì` presente come upstream, `NO` upstream ce l'ha e OxiPad no, `—` upstream non la usa. È ricavata dalle chiavi icona in `menu.rs`, non controllata voce per voce a video.

### Menu File — 35 voci (MANCA 1, NV 26, OK 2, PARZ 6)

| Voce | Scorciatoia | Stato | Icona | Nota |
|---|---|---|---|---|
| Nuovo | Ctrl+N | NV | sì | tooltip che la copriva corretto (X-1) |
| Nuovo da modello |  | PARZ | — | upstream ha il sottomenu LaTeX › article/beamer/report; OxiPad elenco piatto |
| ↳ Python |  | NV | — |  |
| ↳ HTML |  | NV | — |  |
| ↳ Markdown |  | NV | — |  |
| ↳ Bash |  | NV | — |  |
| ↳ C/C++ |  | NV | — |  |
| ↳ JavaScript |  | NV | — |  |
| ↳ LaTeX |  | NV | — |  |
| ↳ ↳ article |  | NV | — |  |
| ↳ ↳ beamer |  | NV | — |  |
| ↳ ↳ report |  | NV | — |  |
| Apri... | Ctrl+O | NV | sì |  |
| Apri file selezionato | Ctrl+Shift+O | NV | sì |  |
| File recenti |  | NV | — |  |
| ↳ Nessun risultato trovato per "". |  | OK | — | non applicabile: segnaposto dell'export Qt (elenco vuoto): in OxiPad «File › File recenti» è dinamico |
| Salva | Ctrl+S | NV | sì |  |
| Salva come... |  | NV | sì |  |
| Salva tutto | Ctrl+Shift+S | NV | sì |  |
| Ricarica dal disco | Ctrl+Shift+R | NV | sì |  |
| Cronologia locale… |  | OK | sì | F-11 |
| Confronta con file salvato |  | NV | sì |  |
| Ripristina come |  | NV | — |  |
| ↳ Ricarica dal disco |  | NV | — |  |
| ↳ File recenti |  | NV | — |  |
| Proprietà | Ctrl+Shift+V | OK | sì | dialogo visto |
| Impostazioni pagina |  | OK | sì | D-07 |
| Stampa... | Ctrl+P | OK | sì | D-08 |
| Anteprima di stampa |  | OK | sì | D-09 |
| Genera PDF |  | OK | sì | testo semplice come upstream |
| Esporta come… |  | ✅ | — | pandoc o ripiego Rust per il Markdown: F-09 |
| Chiudi | Ctrl+W | NV | sì |  |
| Chiudi gli altri |  | NV | sì |  |
| Chiudi tutto | Ctrl+Shift+W | NV | sì |  |
| Esci | Ctrl+Q | NV | sì |  |

### Menu Modifica — 16 voci (NV 16)

| Voce | Scorciatoia | Stato | Icona | Nota |
|---|---|---|---|---|
| Annulla | Ctrl+Z | NV | sì | tooltip che la copriva corretto (X-1) |
| Ripeti | Ctrl+Y | NV | sì |  |
| Taglia | Ctrl+X | NV | sì |  |
| Copia | Ctrl+C | NV | sì |  |
| Incolla | Ctrl+V | NV | sì |  |
| Elimina | Del | NV | sì |  |
| Seleziona tutto | Ctrl+A | NV | sì |  |
| Copia percorso file |  | NV | sì |  |
| Copia nome file |  | NV | sì |  |
| 🖊  Multi-cursore |  | NV | — |  |
| ↳ Seleziona prossima occorrenza | Ctrl+D | NV | — |  |
| ↳ Seleziona tutte le occorrenze | Ctrl+Shift+D | NV | — |  |
| ↳ Aggiungi cursore sopra | Ctrl+Alt+Up | NV | — |  |
| ↳ Aggiungi cursore sotto | Ctrl+Alt+Down | NV | — |  |
| ↳ Inserisci numeri incrementali | Ctrl+Alt+Shift+C | NV | — |  |
| ↳ Rimuovi cursori extra | Esc | NV | — |  |

### Menu Testo — 27 voci (NV 26, PARZ 1)

| Voce | Scorciatoia | Stato | Icona | Nota |
|---|---|---|---|---|
| Grassetto | Ctrl+B | NV | sì | tooltip che la copriva corretto (X-1) |
| Corsivo | Ctrl+I | NV | sì |  |
| Barrato | Ctrl+Shift+X | NV | sì |  |
| Avvolgi in Ambiente... | Alt+E | NV | sì | upstream usa anch'esso un campo di testo (`QInputDialog`): D-12 |
| Commenta/Decommenta riga | Ctrl+E | NV | sì |  |
| Commenta riga(e) |  | NV | sì |  |
| Decommenta riga(e) |  | NV | sì |  |
| Allinea Tabella | Alt+T | NV | sì |  |
| Converti in tabella |  | NV | — |  |
| ↳ Markdown | Ctrl+Alt+T | NV | — |  |
| ↳ LaTeX tabularx |  | NV | — |  |
| Aumenta indentazione | Ctrl+Shift+I | NV | sì |  |
| Diminuisci indentazione | Ctrl+U | NV | sì |  |
| Indentazione intelligente |  | NV | sì |  |
| Rimuovi spazi finali |  | NV | sì |  |
| Converti tab in spazi |  | NV | sì |  |
| Converti spazi in tab |  | NV | sì |  |
| Column editor… | Alt+C | NV | sì |  |
| Unisci righe |  | NV | sì |  |
| Interruzione riga |  | NV | sì |  |
| Riflusso righe/blocco |  | NV | sì |  |
| MAIUSCOLO |  | NV | sì |  |
| minuscolo |  | NV | sì |  |
| Prima Lettera Maiuscola |  | NV | sì |  |
| iNVERTI mAIUSCOLO/mINUSCOLO | Ctrl+Alt+U | NV | sì |  |
| Inserisci data/ora |  | NV | sì |  |
| Formatta documento | Alt+Shift+F | NV | sì |  |

### Menu Righe — 13 voci (NV 13)

| Voce | Scorciatoia | Stato | Icona | Nota |
|---|---|---|---|---|
| Ordina righe... |  | NV | sì | tooltip che la copriva corretto (X-1) |
| Ordina righe crescente |  | NV | sì |  |
| Ordina righe decrescente |  | NV | sì |  |
| Ordina per lunghezza (↑) |  | NV | sì |  |
| Ordina per lunghezza (↓) |  | NV | sì |  |
| Ordina casualmente |  | NV | sì |  |
| Rimuovi righe duplicate (ordinate) |  | NV | sì |  |
| Rimuovi righe duplicate (in ordine) |  | NV | sì |  |
| Rimuovi righe uniche |  | NV | sì |  |
| Mantieni righe uniche |  | NV | sì |  |
| Rimuovi righe vuote |  | NV | sì |  |
| Rimuovi righe solo spazi |  | NV | sì |  |
| Rimuovi ogni N-esima riga... |  | NV | sì |  |

### Menu Cerca — 23 voci (MANCA 2, NV 16, PARZ 5)

| Voce | Scorciatoia | Stato | Icona | Nota |
|---|---|---|---|---|
| Ricerca incrementale | Ctrl+Shift+F2 | OK | sì | F-06 |
| Elenco dei comandi... | Ctrl+Shift+P | NV | sì | tooltip che la copriva corretto (X-1) |
| Vai a... (file, riga, simbolo) | Ctrl+Shift+G | NV | sì |  |
| Ricerca rapida... | Ctrl+F | NV | — | ora è nel menu Cerca con Ctrl+F (porta il cursore nella barra rapida) |
| Cerca... | Ctrl+Shift+F | OK | sì | dock a 4 schede con elenco delle occorrenze, cronologia «▾» nei campi, pannello fluttuante e trasparente (D-01) |
| Cerca successivo | F3 | NV | sì |  |
| Cerca precedente | Shift+F3 | NV | sì |  |
| Sostituisci... | Ctrl+H | OK | sì | come sopra: D-01 |
| Cerca e Sostituisci nella directory... | Ctrl+Alt+F | OK | sì | scheda del dock (D-01); come sopra |
| Cerca e Sostituisci nei documenti aperti | Ctrl+Shift+H | OK | — | scheda del dock con sostituzione (D-01); come sopra |
| Vai alla riga... | Ctrl+G | NV | sì |  |
| Vai alla corrispondenza (parentesi/ambiente) | Ctrl+] | NV | sì |  |
| Aggiungi/Rimuovi bookmark | Ctrl+F2 | NV | sì |  |
| Prossimo bookmark | F2 | NV | sì |  |
| Bookmark precedente | Shift+F2 | NV | sì |  |
| Rimuovi tutti i bookmark |  | NV | sì |  |
| Evidenziazione automatica parola |  | OK | sì | E-01 |
| Evidenzia in Rosso (Ctrl+1) | Ctrl+1 | NV | sì |  |
| Evidenzia in Verde (Ctrl+2) | Ctrl+2 | NV | sì |  |
| Evidenzia in Blu (Ctrl+3) | Ctrl+3 | NV | sì |  |
| Evidenzia in Arancione (Ctrl+4) | Ctrl+4 | NV | sì |  |
| Evidenzia in Viola (Ctrl+5) | Ctrl+5 | NV | sì |  |
| Rimuovi tutti i mark | Ctrl+0 | ✅ | sì | Ctrl+0 toglie i marchi se ce ne sono, altrimenti zoom predefinito (upstream la scorciatoia doppia non fa nulla) |

### Menu Visualizza — 38 voci (BUG 1, MANCA 1, NV 27, PARZ 9)

| Voce | Scorciatoia | Stato | Icona | Nota |
|---|---|---|---|---|
| Barra degli strumenti |  | NV | sì | tooltip che la copriva corretto (X-1) |
| Personalizza barra degli strumenti… |  | ✅ | sì | due elenchi, catalogo completo: D-11 |
| Barra di ricerca rapida |  | NV | — |  |
| Toolbar linguaggio (LaTeX/Markdown) | Ctrl+Shift+L | ✅ | sì | barre confrontate a vista e col riferimento vivo: G-05/G-06 |
| Barra di stato |  | ✅ | sì | campi, ordine e RAM/CPU da subito: G-09 |
| Numeri di riga |  | NV | sì |  |
| Margine piega |  | NV | sì |  |
| Mostra spazi e tab |  | NV | sì |  |
| Mostra fine riga |  | NV | sì |  |
| Minimappa |  | NV | sì |  |
| Minimap: anteprima hover |  | NV | sì |  |
| Pannello compilazione e terminale | Ctrl+` | OK | sì | barra Profilo/Override, Stop, AI, Terminale; schede Log/Errori (N)/Diagnostica/Task con comando libero, PTY e input |
| Terminale | Ctrl+Shift+` | OK | sì | emulatore VT (alacritty_terminal) nel pannello Build come 2.3.1 |
| File Browser | Ctrl+Shift+E | OK | sì | F-07 |
| Gestione progetti |  | OK | sì | F-08 |
| Pannello caratteri |  | NV | sì |  |
| Riferimenti LaTeX globali |  | NV | — |  |
| Mostra/Nascondi anteprima | F12 | PARZ | sì | PDF e Markdown ok; .tex senza PDF mostra la struttura (X-4); Markdown grande a parti (X-6 chiuso) |
| Ingrandisci | Ctrl+= | NV | sì |  |
| Rimpicciolisci | Ctrl+- | NV | sì |  |
| Zoom predefinito | Ctrl+0 | NV | sì |  |
| Vista divisa |  | NV | sì |  |
| ↳ Dividi vista (sinistra/destra) | Ctrl+Alt+2 | NV | sì |  |
| ↳ Dividi vista (sopra/sotto) | Ctrl+Alt+3 | NV | sì |  |
| ↳ Ruota split view | Ctrl+Alt+R | NV | sì |  |
| ↳ Sposta tab nell'altro pannello | Ctrl+Alt+M | NV | sì |  |
| ↳ Sincronizza cursore tra pannelli |  | NV | sì |  |
| ↳ Sincronizza zoom tra pannelli |  | NV | sì |  |
| ↳ Chiudi split view | Ctrl+Alt+1 | NV | sì |  |
| ↳ Chiudi pannello | Ctrl+Alt+W | NV | — |  |
| Modalità scrittura (senza distrazioni) | F11 | NV | sì |  |
| Modalità dattilografo (riga centrata) |  | NV | sì |  |
| Modalità testo semplice | Ctrl+Alt+N | NV | sì |  |
| Modifiche Git a margine (gutter) |  | NV | sì |  |
| Git Blame inline (autore per riga) |  | NV | sì |  |
| Lista delle funzioni | Ctrl+Alt+G | OK | sì | F-02 |
| Lista degli include | — | OK | sì | F-03 |
| Struttura JSON/XML | Ctrl+Shift+J | OK | sì | F-10 |

### Menu Documento — 88 voci (NV 86, PARZ 2)

| Voce | Scorciatoia | Stato | Icona | Nota |
|---|---|---|---|---|
| A capo automatico | Alt+Z | NV | sì | tooltip che la copriva corretto (X-1) |
| Indentazione automatica |  | NV | sì |  |
| Auto-indenta su incolla |  | NV | sì |  |
| Auto-chiusura parentesi/virgolette |  | NV | sì |  |
| Controllo Ortografico | F4 | PARZ | sì | richiede `hunspell` esterno; comandi LaTeX esclusi (E-06) |
| Revisione ortografica... | Shift+F4 | OK | sì | D-03 |
| Tipografia intelligente |  | NV | — |  |
| Focus paragrafo |  | NV | — |  |
| Lingua dizionario |  | NV | — |  |
| ↳ Italiano |  | NV | — |  |
| ↳ English |  | NV | — |  |
| ↳ Deutsch |  | NV | — |  |
| ↳ Français |  | NV | — |  |
| ↳ Español |  | NV | — |  |
| ↳ Polski |  | NV | — |  |
| Tipo di indentazione |  | NV | sì |  |
| ↳ Dimensione tab (Tab) |  | NV | — |  |
| ↳ Usa spazi al posto di tab |  | NV | — |  |
| Larghezza indentazione |  | NV | sì |  |
| Sola lettura |  | NV | sì |  |
| Scrivi BOM Unicode |  | NV | sì |  |
| Segui il file (tail -f) |  | NV | sì |  |
| Imposta tipo di file |  | NV | — |  |
| ↳ Auto |  | NV | — |  |
| ↳ Bash/Shell |  | NV | — |  |
| ↳ C# |  | NV | — |  |
| ↳ C/C++ |  | NV | — |  |
| ↳ CMake |  | NV | — |  |
| ↳ CSS |  | NV | — |  |
| ↳ Dart |  | NV | — |  |
| ↳ Diff |  | NV | — |  |
| ↳ Elixir |  | NV | — |  |
| ↳ Go |  | NV | — |  |
| ↳ HTML |  | NV | — |  |
| ↳ Haskell |  | NV | — |  |
| ↳ INI/Config |  | NV | — |  |
| ↳ JSON |  | NV | — |  |
| ↳ Java |  | NV | — |  |
| ↳ JavaScript |  | NV | — |  |
| ↳ Julia |  | NV | — |  |
| ↳ Kotlin |  | NV | — |  |
| ↳ LaTeX |  | NV | — |  |
| ↳ Lua |  | NV | — |  |
| ↳ Makefile |  | NV | — |  |
| ↳ Markdown |  | NV | — |  |
| ↳ PHP |  | NV | — |  |
| ↳ Python |  | NV | — |  |
| ↳ R |  | NV | — |  |
| ↳ Ruby |  | NV | — |  |
| ↳ Rust |  | NV | — |  |
| ↳ SQL |  | NV | — |  |
| ↳ Scala |  | NV | — |  |
| ↳ Swift |  | NV | — |  |
| ↳ TOML |  | NV | — |  |
| ↳ Testo normale |  | NV | — |  |
| ↳ TypeScript |  | NV | — |  |
| ↳ XML |  | NV | — |  |
| ↳ YAML |  | NV | — |  |
| ↳ reStructuredText |  | NV | — |  |
| Imposta codifica |  | NV | — |  |
| ↳ UTF-8 |  | NV | — |  |
| ↳ UTF-8 BOM |  | NV | — |  |
| ↳ UTF-16 LE |  | NV | — |  |
| ↳ UTF-16 BE |  | NV | — |  |
| ↳ ISO-8859-1 (Latin-1) |  | NV | — |  |
| ↳ ISO-8859-15 |  | NV | — |  |
| ↳ Windows-1252 |  | NV | — |  |
| ↳ GB2312 |  | NV | — |  |
| ↳ GBK |  | NV | — |  |
| ↳ Big5 |  | NV | — |  |
| ↳ KOI8-R |  | NV | — |  |
| ↳ ASCII |  | NV | — |  |
| Imposta fine riga |  | NV | — |  |
| ↳ LF (Unix) |  | NV | — |  |
| ↳ CRLF (Windows) |  | NV | — |  |
| ↳ CR (Mac) |  | NV | — |  |
| Clona documento |  | NV | sì |  |
| Piega tutto |  | NV | sì |  |
| Espandi tutto |  | NV | sì |  |
| Rimuovi marcatori |  | NV | sì |  |
| Rimuovi indicatori di errore |  | NV | sì |  |
| Segna/desegna attività | Ctrl+Alt+L | NV | — |  |
| Inserisci/aggiorna indice Markdown | Ctrl+Shift+U | NV | sì |  |
| Inserisci wikilink Markdown |  | NV | sì |  |
| Mostra backlink Markdown |  | NV | sì |  |
| Conteggio parole |  | NV | sì |  |
| Frequenza parole... |  | NV | sì |  |
| Obiettivo di scrittura... |  | NV | sì | casella numerica come il `getInt` di upstream: D-12 |

### Menu Strumenti — 24 voci (MANCA 0, NV 16, PARZ 3, ✅ 5)

| Voce | Scorciatoia | Stato | Icona | Nota |
|---|---|---|---|---|
| Registra macro |  | NV | sì | tooltip che la copriva corretto (X-1) |
| Ferma registrazione |  | NV | sì |  |
| Esegui macro |  | NV | sì |  |
| Esegui macro N volte... |  | NV | sì |  |
| Salva macro... |  | NV | sì |  |
| Carica macro... |  | NV | sì |  |
| Gestione sessioni... |  | NV | sì |  |
| Confronta file... |  | NV | sì |  |
| Selettore colori... |  | NV | sì |  |
| Tester espressioni regolari... |  | NV | sì |  |
| Convertitore numeri... |  | NV | sì |  |
| Statistiche colonna… | Ctrl+Alt+S | NV | sì |  |
| Genera testo segnaposto (Lorem Ipsum)… |  | NV | sì |  |
| Converti testo… |  | NV | sì |  |
| Editor scorciatoie... |  | NV | sì | la chiusura con dialoghi impilati è corretta (X-2) |
| Ricarica configurazione |  | NV | — |  |
| Preferenze... | Ctrl+Alt+P | PARZ | sì | stesse schede e pulsanti (2026-12-13); i controlli interni differiscono ancora in parte: D-02 |
| Apri terminale qui |  | NV | sì |  |
| Format Document | Ctrl+Alt+Shift+D | ✅ | sì | plugin formatter, intero documento: P-02 |
| Format Selection | Ctrl+Alt+Shift+S | ✅ | sì | plugin formatter, solo selezione: P-02 |
| Preferenze Formatter… |  | ✅ | sì | comandi per linguaggio e format-on-save: P-02 |
| Cifra/Decifra |  | ✅ | sì | sottomenu come upstream: P-03 |
| ↳ Cifra testo selezionato… | Ctrl+Shift+E | ✅ | sì | AES-256-GCM e ChaCha20-Poly1305 (Ctrl+Shift+E con selezione vince sul file browser): P-03 |
| ↳ Decifra testo selezionato… | Ctrl+Shift+W | OK | sì | moderni e tutti i legacy di upstream (GCM, ChaCha, AES-256/128-CBC, 3DES-CBC, DES-CBC, XOR, Cesare): P-03 |

### Menu Compila/Esegui — 24 voci (NV 24)

| Voce | Scorciatoia | Stato | Icona | Nota |
|---|---|---|---|---|
| Esegui | F5 | NV | sì | tooltip che la copriva corretto (X-1) |
| Compila | F6 | NV | sì |  |
| Build | F7 | NV | sì |  |
| Compila e mostra |  | NV | — |  |
| Interrompi |  | NV | sì |  |
| Profili di compilazione... | F8 | NV | sì |  |
| Errore successivo | Alt+Down | NV | sì |  |
| Errore precedente | Alt+Up | NV | sì |  |
| Pulisci file ausiliari LaTeX prima della compilazione |  | NV | — |  |
| Pulisci file ausiliari LaTeX dopo la compilazione |  | NV | — |  |
| Mantieni il file .synctex.gz |  | NV | — |  |
| Pulisci file ausiliari ora |  | NV | — |  |
| ⚡ Modalità Draft (nessun pdf prodotto) |  | NV | — |  |
| Esegui automaticamente i tool ausiliari LaTeX |  | NV | — |  |
| Pulisci e rilancia automaticamente se gli ausiliari LaTeX sono corrotti |  | NV | — |  |
| Compila al salvataggio |  | NV | — |  |
| Compila durante la modifica |  | NV | — |  |
| Compila quando cambiano file del progetto |  | NV | — |  |
| Errori unificati (LSP + Build) |  | NV | — |  |
| Vai alla definizione | Ctrl+F12 | NV | sì |  |
| Mostra riferimenti | Shift+F12 | NV | sì |  |
| Rinomina simbolo | Shift+F6 | NV | sì |  |
| Formatta documento (LSP) | Ctrl+Alt+Shift+F | NV | sì |  |
| Mostra diagnostici |  | NV | sì |  |

### Menu Plugin — 28 voci (MANCA 5, OK 4, PARZ 12, ✅ 7)

| Voce | Scorciatoia | Stato | Icona | Nota |
|---|---|---|---|---|
| Gestione plugin... |  | ✅ | sì | `plugin_manager.rs` (P-00, 2026-12-13) |
| AI Assistant | Ctrl+Alt+A | ✅ | ✅ | `ai_panel.rs` (P-01, 2026-12-13) |
| Cronologia appunti | Ctrl+Alt+V | ✅ | ✅ | `clip_history.rs` (P-04, 2026-12-13) |
| Confronta e unisci… | F9 | ✅ | ✅ | `compare_view.rs` (P-05, 2026-12-13) |
| Database |  | ✅ | ✅ | scheda database `db_tab.rs` (P-06, 2026-12-13); Oracle fuori ambito (ADR 0017) |
| ↳ Nuova connessione… |  | MANCA | — | vedi voce superiore |
| ↳ Connessioni salvate… |  | MANCA | — | vedi voce superiore |
| ↳ Gestione driver… |  | MANCA | — | vedi voce superiore |
| Navigatore FTP/SFTP/SMB |  | ✅ | ✅ | `ftp_panel.rs` + crate `oxi-remote` (P-07, 2026-12-13) |
| Git |  | OK | sì | pannello come upstream (Status/Log/Diff/Branch/Config, commit con scelta dei file, scarta, token); SVN fuori ambito (ADR-0016) |
| Visualizzatore Hex | Ctrl+Alt+H | ✅ | ✅ | dock `hex_view.rs` (P-09, 2026-12-13) |
| LanguageTool locale |  | ✅ | — | controllo con output, attiva/disattiva e impostazioni: P-10 |
| ↳ Attiva controllo LanguageTool |  | ✅ | — | impostazione persistente |
| ↳ Controlla documento corrente |  | ✅ | — | plugin LanguageTool |
| ↳ Impostazioni... |  | ✅ | — | dialogo impostazioni |
| Visualizzatore PDF |  | ✅ | sì | scheda dedicata con la barra di upstream (miniature, segnalibri, zoom, ricerca, link, lente, stampa): P-11 |
| ↳ Apri PDF… |  | ✅ | — | sceglie il file e lo apre in una scheda (riusata se già aperta): P-11 |
| REST Client | Ctrl+Alt+R | ✅ | sì | scheda REST del pannello in basso `rest_panel.rs` (P-12, 2026-12-13) |
| Editor Rich Text |  | OK | NO | fuori ambito (decisione del 2026-12-12) |
| ↳ Nuovo documento |  | OK | — | fuori ambito (decisione del 2026-12-12) |
| ↳ Apri documento… |  | OK | — | fuori ambito (decisione del 2026-12-12) |
| ↳ Scarica dipendenze Jodit… |  | OK | — | fuori ambito (decisione del 2026-12-12) |
| Cerca PQ | Ctrl+Alt+F | ✅ | sì | scheda PQ del pannello in basso `pq_panel.rs` (P-14, 2026-12-13) |
| Foglio di calcolo |  | ✅ | ✅ | scheda foglio `sheet_tab.rs` (P-15, 2026-12-13) |
| ↳ Apri foglio... |  | ✅ | — | CSV/TSV/Excel/ODS: P-15 |
| Ricerca Web |  | ✅ | — | `web_search.rs` (P-16, 2026-12-13) |
| ↳ Web Search |  | MANCA | — | vedi voce superiore |
| ↳ Impostazioni Ricerca Web… |  | MANCA | — | vedi voce superiore |

### Menu LaTeX — 218 voci (MANCA 1, NV 214, OK 1, PARZ 2)

| Voce | Scorciatoia | Stato | Icona | Nota |
|---|---|---|---|---|
| \documentclass |  | NV | — |  |
| \usepackage{} |  | NV | — |  |
| Pacchetti AMS |  | NV | — |  |
| \begin{document} |  | NV | — |  |
| \title{} |  | NV | — |  |
| \author{} |  | NV | — |  |
| \date{} |  | NV | — |  |
| \maketitle |  | NV | — |  |
| \tableofcontents |  | NV | — |  |
| Inserisci immagine… |  | ✅ | — | stesso dialogo della barra LaTeX, con `\usepackage{graphicx}`, come upstream (2026-12-13) |
| Tabella rapida… |  | NV | — | menu LaTeX e barra aprono lo stesso dialogo completo, come upstream |
| Avvolgi selezione |  | NV | — |  |
| ↳ itemize |  | NV | — |  |
| ↳ enumerate |  | NV | — |  |
| ↳ center |  | NV | — |  |
| ↳ quote |  | NV | — |  |
| ↳ equation |  | NV | — |  |
| ↳ align |  | NV | — |  |
| ↳ figure |  | NV | — |  |
| ↳ table |  | NV | — |  |
| ↳ verbatim |  | NV | — |  |
| Alterna delimitatori matematica |  | NV | — |  |
| Sezionamento |  | NV | — |  |
| ↳ \part{} |  | NV | — |  |
| ↳ \chapter{} |  | NV | — |  |
| ↳ \section{} |  | NV | — |  |
| ↳ \subsection{} |  | NV | — |  |
| ↳ \subsubsection{} |  | NV | — |  |
| ↳ \paragraph{} |  | NV | — |  |
| ↳ \subparagraph{} |  | NV | — |  |
| ↳ \part*{} |  | NV | — |  |
| ↳ \chapter*{} |  | NV | — |  |
| ↳ \section*{} |  | NV | — |  |
| ↳ \subsection*{} |  | NV | — |  |
| ↳ \subsubsection*{} |  | NV | — |  |
| ↳ Promuovi sezione |  | NV | — |  |
| ↳ Abbassa sezione |  | NV | — |  |
| Ambienti |  | NV | — |  |
| ↳ \begin{abstract} |  | NV | — |  |
| ↳ \begin{center} |  | NV | — |  |
| ↳ \begin{flushleft} |  | NV | — |  |
| ↳ \begin{flushright} |  | NV | — |  |
| ↳ \begin{verbatim} |  | NV | — |  |
| ↳ \begin{verbatim*} |  | NV | — |  |
| ↳ \begin{quote} |  | NV | — |  |
| ↳ \begin{quotation} |  | NV | — |  |
| ↳ \begin{verse} |  | NV | — |  |
| ↳ \begin{minipage} |  | NV | — |  |
| ↳ \begin{figure} |  | NV | — |  |
| ↳ \begin{equation} |  | NV | — |  |
| ↳ \begin{align} |  | NV | — |  |
| ↳ \begin{align*} |  | NV | — |  |
| Ambienti lista |  | NV | — |  |
| ↳ \begin{itemize} |  | NV | — |  |
| ↳ \begin{enumerate} |  | NV | — |  |
| ↳ \begin{description} |  | NV | — |  |
| ↳ \item |  | NV | — |  |
| ↳ \item[] |  | NV | — |  |
| Scatole |  | NV | — |  |
| ↳ \mbox{} |  | NV | — |  |
| ↳ \fbox{} |  | NV | — |  |
| ↳ \makebox[]{} |  | NV | — |  |
| ↳ \framebox[]{} |  | NV | — |  |
| ↳ \parbox{}{} |  | NV | — |  |
| ↳ \raisebox{}{} |  | NV | — |  |
| ↳ \rule{}{} |  | NV | — |  |
| Stili di carattere |  | NV | — |  |
| ↳ \textbf{} |  | NV | — |  |
| ↳ \textit{} |  | NV | — |  |
| ↳ \texttt{} |  | NV | — |  |
| ↳ \textrm{} |  | NV | — |  |
| ↳ \textsf{} |  | NV | — |  |
| ↳ \textsc{} |  | NV | — |  |
| ↳ \textsl{} |  | NV | — |  |
| ↳ \emph{} |  | NV | — |  |
| ↳ \underline{} |  | NV | — |  |
| ↳ \textnormal{} |  | NV | — |  |
| Dimensione font |  | NV | — |  |
| ↳ \tiny |  | NV | — |  |
| ↳ \scriptsize |  | NV | — |  |
| ↳ \footnotesize |  | NV | — |  |
| ↳ \small |  | NV | — |  |
| ↳ \normalsize |  | NV | — |  |
| ↳ \large |  | NV | — |  |
| ↳ \Large |  | NV | — |  |
| ↳ \LARGE |  | NV | — |  |
| ↳ \huge |  | NV | — |  |
| ↳ \Huge |  | NV | — |  |
| Ambienti tabella |  | NV | — |  |
| ↳ \begin{table} |  | NV | — |  |
| ↳ \begin{tabular} |  | NV | — |  |
| ↳ \begin{tabularx} |  | NV | — |  |
| ↳ \begin{longtable} |  | NV | — |  |
| ↳ \begin{xltabular} |  | NV | — |  |
| ↳ \begin{tblr} |  | NV | — |  |
| ↳ \begin{array} |  | NV | — |  |
| Spazio Orizzontale |  | NV | — |  |
| ↳ \hspace{} |  | NV | — |  |
| ↳ \hspace*{} |  | NV | — |  |
| ↳ \hfill |  | NV | — |  |
| ↳ \hrulefill |  | NV | — |  |
| ↳ \dotfill |  | NV | — |  |
| ↳ \quad |  | NV | — |  |
| ↳ \qquad |  | NV | — |  |
| ↳ \enspace |  | NV | — |  |
| ↳ \,  (spazio sottile) |  | NV | — |  |
| ↳ \:  (spazio medio) |  | NV | — |  |
| ↳ \;  (spazio spesso) |  | NV | — |  |
| ↳ \ (spazio forzato) |  | NV | — |  |
| ↳ \noindent |  | NV | — |  |
| ↳ \indent |  | NV | — |  |
| Spaziatura verticale |  | NV | — |  |
| ↳ \vspace{} |  | NV | — |  |
| ↳ \vspace*{} |  | NV | — |  |
| ↳ \vfill |  | NV | — |  |
| ↳ \smallskip |  | NV | — |  |
| ↳ \medskip |  | NV | — |  |
| ↳ \bigskip |  | NV | — |  |
| ↳ \\ (a capo) |  | NV | — |  |
| ↳ \\[] (a capo con spazio) |  | NV | — |  |
| ↳ \newline |  | NV | — |  |
| ↳ \newpage |  | NV | — |  |
| ↳ \clearpage |  | NV | — |  |
| ↳ \cleardoublepage |  | NV | — |  |
| Accenti internazionali |  | NV | — |  |
| ↳ \'{} — acuto (á é) |  | NV | — |  |
| ↳ \`{} — grave (à è) |  | NV | — |  |
| ↳ \^{} — circonflesso (â ê) |  | NV | — |  |
| ↳ \"{}  — dieresi (ä ë) |  | NV | — |  |
| ↳ \~{} — tilde (ã ñ) |  | NV | — |  |
| ↳ \={} — macron (ā ē) |  | NV | — |  |
| ↳ \.{} — punto (ḃ ċ) |  | NV | — |  |
| ↳ \u{} — breve (ă ĕ) |  | NV | — |  |
| ↳ \v{} — caron (č š) |  | NV | — |  |
| ↳ \c{} — cediglia (ç) |  | NV | — |  |
| ↳ \H{} — doppio acuto (ő) |  | NV | — |  |
| ↳ \d{} — punto sotto (ạ) |  | NV | — |  |
| ↳ \b{} — barra sotto (ḇ) |  | NV | — |  |
| Inserisci/includi File |  | NV | — |  |
| ↳ \input{} |  | NV | — |  |
| ↳ \include{} |  | NV | — |  |
| ↳ \includeonly{} |  | NV | — |  |
| ↳ Inserisci immagine… |  | ✅ | — | stesso dialogo della barra LaTeX (2026-12-13) |
| ↳ \bibliography{} |  | NV | — |  |
| ↳ \bibliographystyle{} |  | NV | — |  |
| Commenti di revisione (changes) |  | NV | — |  |
| ↳ \added{} |  | NV | — |  |
| ↳ \deleted{} |  | NV | — |  |
| ↳ \replaced{}{} |  | NV | — |  |
| ↳ \comment{} |  | NV | — |  |
| ↳ \usepackage[final]{changes} |  | NV | — |  |
| Riferimenti incrociati |  | NV | — |  |
| ↳ \label{} |  | NV | — |  |
| ↳ \ref{} |  | NV | — |  |
| ↳ \pageref{} |  | NV | — |  |
| ↳ \eqref{} |  | NV | — |  |
| ↳ \cite{} |  | NV | — |  |
| ↳ \cite[]{} |  | NV | — |  |
| ↳ Scegli citazione… |  | NV | — |  |
| ↳ \nocite{} |  | NV | — |  |
| ↳ \footnote{} |  | NV | — |  |
| ↳ \endnote{} |  | NV | — |  |
| Bibliografia |  | NV | — |  |
| ↳ @article |  | NV | — |  |
| ↳ @book |  | NV | — |  |
| ↳ @inproceedings |  | NV | — |  |
| ↳ @incollection |  | NV | — |  |
| ↳ @misc |  | NV | — |  |
| ↳ @phdthesis |  | NV | — |  |
| ↳ @techreport |  | NV | — |  |
| ↳ @unpublished |  | NV | — |  |
| ↳ BibTeX Wizard... |  | NV | — |  |
| ↳ Importa file BibTeX… |  | NV | — |  |
| ↳ Editor BibTeX… |  | ✅ | sì | dialogo tabellare `bib_editor.rs` (P-17, 2026-12-13) |
| ↳ Formatta file .bib |  | NV | — |  |
| ↳ Ordina per chiave |  | NV | — |  |
| ↳ Ordina per anno (discendente) |  | NV | — |  |
| ↳ Controlla chiavi duplicate |  | NV | — |  |
| Inserisci riferimento all'etichetta successiva | Ctrl+Alt+R | NV | — |  |
| Inserisci riferimento all'etichetta precedente |  | NV | — |  |
| Modifica tabelle |  | NV | — |  |
| ↳ Inserisci riga sopra |  | NV | — |  |
| ↳ Inserisci riga sotto |  | NV | — |  |
| ↳ Inserisci colonna a sinistra |  | NV | — |  |
| ↳ Inserisci colonna a destra |  | NV | — |  |
| ↳ Elimina riga |  | NV | — |  |
| ↳ Elimina colonna |  | NV | — |  |
| Aggiungi commenti magici… |  | NV | — |  |
| ↳ % !TEX root = |  | NV | — |  |
| ↳ % !TEX program = pdflatex |  | NV | — |  |
| ↳ % !TEX program = lualatex |  | NV | — |  |
| ↳ % !TEX program = xelatex |  | NV | — |  |
| ↳ % !TEX program = tectonic |  | NV | — |  |
| ↳ % !TEX encoding = UTF-8 |  | NV | — |  |
| ↳ % !TEX spellcheck = it_IT |  | NV | — |  |
| ↳ % !TEX spellcheck = en_US |  | NV | — |  |
| ↳ % !BIB program = bibtex |  | NV | — |  |
| ↳ % !BIB program = biber |  | NV | — |  |
| ↳ % !arara: pdflatex |  | NV | — |  |
| ↳ % !arara: xelatex |  | NV | — |  |
| ↳ % !arara: lualatex |  | NV | — |  |
| Strumenti progetto |  | NV | — |  |
| ↳ Assistente tabelle/equazioni/ambienti… |  | NV | — |  |
| ↳ Palette simboli LaTeX… |  | NV | — |  |
| ↳ Dashboard progetto… |  | NV | — |  |
| ↳ Ricette di compilazione… |  | NV | — |  |
| ↳ Verifica toolchain… |  | NV | — |  |
| ↳ Riferimenti globali |  | NV | — |  |
| ↳ ChkTeX / lacheck / latexindent / tex-fmt… |  | NV | — |  |
| ↳ ChkTeX automatico al salvataggio |  | NV | — |  |
| ↳ Indici e glossari |  | NV | — |  |
| ↳ ↳ \makeindex |  | NV | — |  |
| ↳ ↳ \makeglossaries |  | NV | — |  |
| ↳ ↳ \makenomenclature |  | NV | — |  |
| ↳ ↳ Esegui makeindex |  | NV | — |  |
| ↳ ↳ Esegui makeglossaries |  | NV | — |  |
| ↳ ↳ Esegui nomencl |  | NV | — |  |
| ↳ ✓ Acceleratore C++ LaTeX attivo |  | OK | — | non applicabile: in Rust il lexer è già nativo |

### Menu Aiuto — 6 voci (MANCA 0, NV 4, OK 1, ✅ 1)

| Voce | Scorciatoia | Stato | Icona | Nota |
|---|---|---|---|---|
| Aiuto contestuale | F1 | ✅ | sì | ricerca nel manuale per titoli e grassetti, salto alla sezione: E-08 |
| Manuale |  | NV | sì |  |
| Informazioni su NotePadPQ... |  | NV | sì |  |
| Informazioni su Qt... |  | OK | **NO** | non applicabile |
| Controlla aggiornamenti... |  | NV | sì |  |
| Supporta il progetto (PayPal)... |  | NV | sì |  |

### Menu Finestre

| Voce | Stato | Nota |
|---|---|---|
| elenco dei documenti aperti | NV | presente, con `Alt+1…9` e `Ctrl+Tab` (extra) |

### Menu Markdown

Non esiste in NotePadPQ: è un extra di OxiPad approvato con ADR-0013. Va tenuto, ma non sostituisce la barra Markdown (G-06).