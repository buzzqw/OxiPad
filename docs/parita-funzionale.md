# Parità funzionale OxiPad ↔ NotePadPQ 2.3.0 — documento delle mancanze

> Aggiornato il 2026-12-12 (terza ondata di segnalazioni). Metodo: audit
> contro le fixture upstream (`menubar.json`, `actions.json`, manuali,
> sorgente oracle congelato in git) più le segnalazioni d'uso del
> maintainer, implementazione a batch con test dedicati. Stato per voce:
> `chiuso` (con prova) · `in corso` (codice presente, verifica finale da
> completare) · `aperto` (da implementare) · `fuori` (decisione motivata)
> · `non verificabile qui` (manca tool/hardware).

## A. Segnalazioni d'uso del 2026-12-12 (terza ondata)

| # | Segnalazione | Stato | Prova / note |
|---|---|---|---|
| U1 | File › Anteprima di stampa non fa nulla | **chiuso** | `Action::PrintPreview` genera il PDF impaginato del testo corrente (formato/margini/orientamento di Imposta pagina) in un file temporaneo, apre il pannello e lo renderizza; collaudo verifica che il PDF esista e inizi con `%PDF-` (rimosso il gate che la saltava senza TeX) |
| U2 | File › Imposta pagina molto limitato rispetto a NotePadPQ | **chiuso** | Dialogo vero al posto del prompt testuale: formato (A3/A4/A5/B5/Letter/Legal), orientamento verticale/orizzontale, quattro margini in mm, stampante rilevata (`lpstat -d`), Annulla/Salva; formato e margini usati da Stampa, Genera PDF, Anteprima di stampa; collaudo salva A5+orizzontale e verifica persistenza |
| U3 | File › Stampa non funziona / non fa nulla | **chiuso** | Dialogo di conferma con documento, stampante e impostazione di pagina; `lpr` con fallback `lp`; test simula l'invio (`OXIPAD_NO_PRINT`) e verifica l'esito; errori spiegati se CUPS è assente |
| U4 | File › Esporta come… esporta solo in txt | **chiuso** | Chooser di formato e writer reali: PDF (impaginato), DOCX e ODT (ZIP OOXML/ODF minimi con un paragrafo per riga), HTML (Markdown via pulldown-cmark con tabelle GFM, altrimenti `pre` escapato), TeX, TXT; estensione corretta nel nome proposto; collaudo `export_writes_each_format` verifica i byte scritti per pdf/html/docx/txt |
| U5 | Modifica › Multicursore deve funzionare come deve | **chiuso** | Confronto con `editor/multicursor.py`: Ctrl+D (parola sotto il cursore poi occorrenza successiva), Ctrl+Shift+D, Ctrl+Alt+Su/Giù con colonna troncata alla riga reale e nuovo cursore come riferimento, numeri incrementali in una transazione, Esc; digitazione/Invio/Delete/Tab su tutti i cursori e undo singolo coperti dai test di `oxi-editor` (incluso il nuovo `cursore_vertical_tronca_la_colonna_come_scintilla`) |
| U6 | Visualizza › Pannello laterale › Struttura non mostra la struttura di `OBSSv2.tex` | **chiuso** | Causa: la voce di menu *nascondeva* la scheda anche quando non era quella attiva (solo se attiva deve chiudere). Ora attiva la scheda e la mostra; collaudo `left_panel_menu_activates_structure_tab` verifica apertura, attivazione, voci > 0 e, su `samples/OBSSv2.tex` (3 MB), ≥10 voci; secondo click nasconde |
| U7 | Anteprima PDF: zoom (+/−, percentuale), 1:1, adatta larghezza, adatta pagina non funzionano | **chiuso** | Cause: il raster era bloccato al fit (`zoom.min(fit_zoom)`) e l'immagine era sempre `Fill`, quindi lo zoom non aveva effetto visivo. Ora la scala è reale (punti PDF × zoom), il primo render adatta alla larghezza, sopra il fit il pannello scorre in orizzontale; cache invalidata sullo zoom; `pdf_page_metrics` usata da vista e scroll |
| U8 | Anteprima PDF: con hyperlink evidenziati il click non porta al punto | **chiuso** | Causa principale: l'estrazione leggeva solo `annot.Dest` diretto, ma i link interni usano l'azione `/A << /S /GoTo /D ... >>`. Ora risolve azione (`/A /D`, anche array di azioni), `/Dest` diretto e destinazioni per nome; test `page_links_resolve_goto_action_and_named_dest` su 3 forme |
| U9 | Usare per la barra lingua (LaTeX/Markdown) le icone di Nuovo/Apri/Salva/… | **chiuso** | `toolbars.rs`: mappa Azione→icona dalla barra principale, riuso a 18 px per pulsanti e split con fallback al testo; il collaudo `every_toolbar_button_works` resta verde |
| U10 | Uso RAM molto pesante con anteprima PDF/Markdown attiva | **chiuso** | PDF: `prune_pdf_preview` butta handle/crop/link oltre il raggio (`PDF_PREVIEW_KEEP_RADIUS`) attorno all'ancora. Misura 2026-12-12 (release, Xvfb 1200×800): PDF da 500 pagine, anteprima al 76%, 30 cambi pagina avanti → RSS da 117,1 a 125,3 MiB, picco HWM 126,8 MiB, massimo osservato 127,3 MiB: la cache resta limitata (finestra di 5 pagine + raggio 6), non cresce con le pagine visitate |
| U11 | Markdown ~50.000 righe: anteprima lentissima e ~800 MB di RAM | **chiuso** | Oltre 600 righe/blocchi la vista ricca è sostituita da un editor read-only virtualizzato con evidenziazione Markdown (`markdown_source_editor` + `MarkdownPreviewEditor`), cache per revisione e **decisione sul conteggio righe prima del parse**. Misura 2026-12-12 (release, Xvfb 1200×800, file 4,70 MB/50.000 righe): finestra in 168 ms, anteprima F12 tornata inattiva in ~2,0 s, RSS 92,0 → 96,8 MiB (+4,8), picco HWM 98,8 MiB; baseline 200 righe: RSS 72,3 MiB. Test `markdown_50k_lines_uses_the_virtualized_fallback` più i test del pruning PDF |
| U12 | Strumenti › tester espressioni regolari molto inferiore a NotePadPQ | **chiuso** | Port di `ui/regex_tester.py`: quattro flag `i/m/s/x` (verbose incluso in `oxi-regex`), elenco match con offset in **caratteri** e sottorighe dei gruppi (anche non partecipanti come `None`), anteprima sostituzione con `\1`/`\g<nome>`, conteggi e messaggi d'errore guidati, guardia ReDoS come `safe_regex.py`, copia pattern/pulisci tutto e riferimento sintassi; test in `tools.rs` e collaudo menu |
| U13 | Tutte le voci Strumenti sono poco più che bozze | **chiuso** | Tutte le voci hanno un dialogo/comportamento a parità: Convertitore numerico, Lorem Ipsum, Converti testo, Statistiche colonna, Tester regex, Confronta file affiancato con merge, Editor scorciatoie a tabella, macro nominate. Dettaglio e unica differenza dichiarata (formato di persistenza delle scorciatoie) nella tabella §D |

> Nota di processo: i sub-agenti sono terminati per limite di utilizzo del
> servizio; il lavoro di U4/U7/U8/U9/U10/U11 è stato completato o avanzato
> a mano in questa sessione. Restano **aperte** U5 (verifica multicursore),
> U12 (tester regex) e U13 (parità completa Strumenti), più la misura
> numerica di U10/U11.

## B. Chiuso nelle ondate precedenti

Verifica di completezza: `every_action_variant_is_in_a_menu_or_allowlisted`
(tutte le varianti di `Action` in una voce, tranne le due del menu
contestuale scheda) ed `every_menu_item_works` (634+ voci eseguite con
effetti verificati).

- **Tastiera/editor**: Ctrl+←/→ e Ctrl+Shift+←/→ per parola, Ctrl+↑/↓
  colonna obiettivo, Ctrl+Backspace/Delete, Shift+Tab dedent, Tab-indenta
  su selezione, Esc multicursore, Insert/overwrite con indicatore, Enter
  con graffe/dedent/coppia, rimozione extra non upstream (redo
  Ctrl+Shift+Z, scorciatoie Markdown), F11 alternativi, Build F7 distinto.
- **Menu contestuali**: editor completo (ortografia con suggerimenti
  reali, LanguageTool, converti tabella, wikilink, salto semantico
  `\ref`/`\cite`, texdoc/CTAN, AI/web, disabilitazioni), scheda in ordine
  upstream, popup generico su toolbar/outline/file browser/clipboard/
  ricerca/Project Manager, pannello Include List, right-click sulle
  schede dei pannelli split.
- **Smart-paste**: Markdown (URL su selezione → link, immagine → `![]()`);
  LaTeX con immagine negli appunti → PNG + `\includegraphics`.
- **Toolbar principale**: default upstream con separatori, Run nel
  catalogo, ordine e separatori persistiti, Personalizza con ricerca,
  riordino, separatore, ripristino.
- **Preferenze**: `lang_toolbar` spenta come upstream, backup del TOML
  corrotto, PickList fine-riga corretta, migrazione chiave AI in
  `secrets.toml` (+ reset), LanguageTool enabled/auto_start effettivi,
  `autosave_to_backup` reale, pruning `.autosave`, delay di compilazione,
  follow del file browser e auto-refresh della ricerca cablati, sessione
  stantia eliminata, differimento tab corretto (solo file sopra soglia).
- **Ciclo Zed 2**: indice righe e wrap incrementali; simboli workspace nel
  Vai-a; code actions; chooser definizioni/riferimenti; squiggle
  build/LSP ancorati; breadcrumbs; scheda Git (stage, branche con
  guardia, blame in status bar); zoom pannello + reset splitter; toast;
  tab Benvenuto; ricerca regex/parola/cronologia; `settings.toml`
  apribile con reload e chiavi ignote segnalate; update installa-e-riavvia;
  temi con bg/bold/italic + anteprima; segui tema di sistema.
- **Menu**: 460/464 voci (`parity.tsv`), 4 non applicabili motivati.

## C. Fuori ambito / non verificabile qui

- Vim completo, raggruppamento undo diverso da QScintilla, Ctrl+0 in
  contesto editor, Ctrl+Enter: decisioni motivate (vedi storia git).
- Build/LSP reali richiedono TeX Live (il collaudo li salta su questa
  macchina); matrice IME manuale; screen reader bloccati da iced 0.14;
  smart-paste immagine da clipboard da provare su desktop reale.
- Server LSP persistenti, alberi tree-sitter, cache righe formattate,
  font fallback, ANSI completo nel terminale, keymap su file,
  staging per-hunk: rimandi motivati in `docs/zed-ispirazioni.md`.

## D. U13 — voce per voce del menu Strumenti

Confronto con i dialoghi Qt dell'oracle congelato (`git show bba299d^:ui/…`).
«Chiuso» = campi/default/comportamento portati con collaudo; «residuo» =
differenza dichiarata, non un gap silenzioso.

| Voce Strumenti | Stato | Note |
|---|---|---|
| Inizia/Ferma registrazione macro, Esegui macro, Esegui N volte, Salva/Carica macro | chiuso | Registrazione/esecuzione delle ondate precedenti; Salva ora chiede il nome e scrive `macros/<nome>.json` (`{"name","actions"}`, accetta anche il vecchio array), Carica apre il file picker nella cartella `macros/`; collaudo menu su salvataggio e caricamento |
| Sessioni nominate… | chiuso | Chooser con salva/elimina/carica (stessa semantica di `named_sessions.py`); differenze dichiarate: lista in overlay invece di QListWidget e, con documenti modificati, il caricamento viene rifiutato con messaggio invece del dialogo Salva/Scarta/Annulla (scelta che non perde modifiche) |
| Confronta file… | chiuso | Vista affiancata allineata con colori add/delete/change/empty, statistiche differenze, Prec./Succ., merge nei due sensi, «Scegli file B…», «Applica a B» (scrive il file) e limite di 2000 righe disegnate per non costruire migliaia di widget; differenza dichiarata: lettura UTF-8 come il resto dell'app |
| Selettore colore… | chiuso | Port di `color_translator.py` (HEX/RGB/HSL, nome CSS, inserisci/copia) |
| Tester espressioni regolari… | chiuso | Vedi U12 |
| Convertitore numerico… | chiuso | Quattro campi sincronizzati dec/hex/bin/oct, valore iniziale da selezione, campo non valido svuota gli altri, Pulisci/Chiudi |
| Statistiche colonna | chiuso | Tabella a due colonne con le dieci voci dell'oracle, ambito selezione/documento, «Copia tutto» |
| Genera testo segnaposto (Lorem Ipsum)… | chiuso | Paragrafi 1–20, frasi 1–12, separatore riga vuota/a capo/nessuno, primo paragrafo classico, anteprima e Genera/Inserisci/Chiudi |
| Converti testo… | chiuso | Cinque schede (ROT13, URL, Base64, HTML entities, Hex) con encode/decode, scambia, copia output e messaggio d'errore |
| Editor scorciatoie… | chiuso | Tabella azione/scorciatoia/predefinita con filtro, cattura reale del chord (Esc annulla), conflitti bloccati, Assegna/Rimuovi/Ripristina voce/Ripristina tutto, OK/Annulla con ripristino dello stato iniziale. Persistenza in `editor/shortcut_overrides` (chiave = percorso menu non tradotto), non `shortcuts.json`: differenza di formato interno dichiarata |
| Ricarica configurazione, Preferenze…, Apri impostazioni, Apri terminale qui | chiuso | Comportamento delle ondate precedenti |

> Nota: durante il collaudo è emerso e stato corretto un crash reale
> all'avvio con le sette schede laterali (le etichette erano cinque mentre
> gli indici salvati sono sette); ora `left_panel` usa `menu::LEFT_TABS` e
> un test verifica che le due liste restino allineate.
