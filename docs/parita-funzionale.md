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
| U5 | Modifica › Multicursore deve funzionare come deve | **aperto** | Piano: verifica voce per voce (Ctrl+D, Ctrl+Shift+D, cursor sopra/sotto con colonna obiettivo, numeri incrementali, Esc) + test di editing multi-cursore e undo singolo |
| U6 | Visualizza › Pannello laterale › Struttura non mostra la struttura di `OBSSv2.tex` | **chiuso** | Causa: la voce di menu *nascondeva* la scheda anche quando non era quella attiva (solo se attiva deve chiudere). Ora attiva la scheda e la mostra; collaudo `left_panel_menu_activates_structure_tab` verifica apertura, attivazione, voci > 0 e, su `samples/OBSSv2.tex` (3 MB), ≥10 voci; secondo click nasconde |
| U7 | Anteprima PDF: zoom (+/−, percentuale), 1:1, adatta larghezza, adatta pagina non funzionano | **chiuso** | Cause: il raster era bloccato al fit (`zoom.min(fit_zoom)`) e l'immagine era sempre `Fill`, quindi lo zoom non aveva effetto visivo. Ora la scala è reale (punti PDF × zoom), il primo render adatta alla larghezza, sopra il fit il pannello scorre in orizzontale; cache invalidata sullo zoom; `pdf_page_metrics` usata da vista e scroll |
| U8 | Anteprima PDF: con hyperlink evidenziati il click non porta al punto | **chiuso** | Causa principale: l'estrazione leggeva solo `annot.Dest` diretto, ma i link interni usano l'azione `/A << /S /GoTo /D ... >>`. Ora risolve azione (`/A /D`, anche array di azioni), `/Dest` diretto e destinazioni per nome; test `page_links_resolve_goto_action_and_named_dest` su 3 forme |
| U9 | Usare per la barra lingua (LaTeX/Markdown) le icone di Nuovo/Apri/Salva/… | **chiuso** | `toolbars.rs`: mappa Azione→icona dalla barra principale, riuso a 18 px per pulsanti e split con fallback al testo; il collaudo `every_toolbar_button_works` resta verde |
| U10 | Uso RAM molto pesante con anteprima PDF/Markdown attiva | **in corso** | PDF: `prune_pdf_preview` butta handle/crop/link oltre il raggio (`PDF_PREVIEW_KEEP_RADIUS`) attorno all'ancora, ecc. Resta da misurare RAM reale su PDF grande (con `ps_mem`/RSS) e chiudere con un numero |
| U11 | Markdown ~50.000 righe: anteprima lentissima e ~800 MB di RAM | **in corso** | Oltre 600 blocchi (o righe) la vista ricca è sostituita da un editor read-only virtualizzato con evidenziazione Markdown (`markdown_source_editor` + `MarkdownPreviewEditor`), cache per revisione. Resta da misurare tempo/RSS su un file generato da 50k righe e aggiungere il test anti-regressione |
| U12 | Strumenti › tester espressioni regolari molto inferiore a NotePadPQ | **aperto** | Piano: confronto con `ui/regex_tester_dialog.py` dell'oracle, poi parità su flag, elenco match/gruppi, sostituzione con backreference, errori guidati |
| U13 | Tutte le voci Strumenti sono poco più che bozze | **aperto** | Piano: per ogni voce confronto con il dialogo Qt upstream e port a parità (campi, default, OK/Annulla/Applica, messaggi); tabella per voce con eventuali residui dichiarati |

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
