# Parità funzionale OxiPad ↔ NotePadPQ 2.3.0 — documento delle mancanze

> Aggiornato il 2026-12-12, ciclo 2. Metodo: quattro audit indipendenti
> contro le fixture upstream (`menubar.json`, `actions.json`, manuali,
> sorgente oracle congelato in git) e il codice OxiPad, poi implementazione
> a batch con test dedicati. Questo documento si rigenera a ogni ciclo;
> è **vuoto di voci azionabili** quando restano solo decisioni motivate
> (`fuori`) o cose non verificabili su questa macchina. Stato attuale:
> **nessuna voce azionabile aperta**.

Verifica di completezza aggiunta in questo ciclo:
`every_action_variant_is_in_a_menu_or_allowlisted` — tutte le 229
varianti di `Action` compaiono in una voce di menu/palette, tranne
`OpenContainingFolder`/`PinRecentToggle` (menu contestuale scheda, come
upstream). `every_menu_item_works` esegue 634+ voci con effetti verificati.

## A. Tastiera ed editor — chiuse

- Ctrl+←/→ e Ctrl+Shift+←/→ per parola; Ctrl+↑/↓ colonna-obiettivo.
- Ctrl+Backspace/Delete per parola.
- Shift+Tab dedenta; Tab su selezione multi-riga/multi-cursore indenta
  (un solo passo undo).
- Esc collassa i multicursori nell'editor (oltre che chiudere i dialoghi).
- Insert: modalità sovrascrittura (`insert_mode`), indicatore
  «SOVRASCRIVI» in status bar, registrata nelle macro.
- Enter con auto-indent graffe: +1 dopo `{[(`; −1 prima di `}])`;
  coppia `(|)` → tre righe col cursore in mezzo; un passo undo.
- Rimossi extra non upstream: scorciatoie menu Markdown Ctrl+Shift+B/T,
  redo Ctrl+Shift+Z nell'editor.
- Focus Mode: alternativi Ctrl+F11 e Ctrl+Shift+F11 agganciati.
- Build F7 distinto da Compile F6 (voce «Compila completa» dedicata).
- Smart-paste: Markdown (URL su selezione → link, URL immagine → `![]()`);
  LaTeX con immagine negli appunti → salvataggio PNG + `\includegraphics`
  (dialogo nome file); auto-indent su incolla già presente.

### Decisioni motivate (fuori)

- Vim completo (operatori `c`, `V`, Ctrl+R, `.`, registri nominati, text
  object, jump list, `:`): resta il sottoinsieme documentato in `todo.md`;
  Vim non è il target dell'editor (default spento in entrambi).
- Raggruppamento undo 300 ms: equivalente allo storico QScintilla per la
  digitazione contigua; barriere esplicite disponibili.
- Ctrl+0: con focus editor e marchi presenti vince ClearMarks (conflitto
  ereditato anche upstream, stesso contesto).
- Ctrl+Enter nell'editor = Enter: nessun corrispettivo upstream.

## B. Menu contestuali e toolbar — chiusi

- **Menu editor completo**: Taglia/Copia disabilitati senza selezione;
  Incolla (smart, sopra); Seleziona tutto; gruppo ortografico (6 lingue
  con spunta, suggerimenti ≤8 dal dizionario installato, «Aggiungi al
  dizionario» persistito, «Ignora» di sessione; filtro upstream: niente
  parole <3 caratteri né tutte-maiuscole); gruppo LanguageTool dagli
  esiti dell'ultimo controllo (messaggio, Seleziona, Sostituisci con…);
  Converti in tabella per selezione tabellare; Vai al corrispondente;
  Apri wikilink; salto semantico `\ref`/`\cite` nel progetto; texdoc e
  CTAN sulla parola; AI (`Chiedi all'AI`), Wikipedia, DuckDuckGo;
  segni colore 1–5.
- **Menu scheda in ordine upstream**: Chiudi / Chiudi gli altri / Chiudi
  tutti — Copia percorso, Apri cartella contenente, Apri terminale qui
  (disabilitate senza percorso) — Clona documento; in coda Fissa nei
  recenti (extra documentato DIV-021: upstream vive nel menu Recenti,
  non replicabile con i right-click delle voci iced). Rimossa la voce
  estranea «Ricarica dal disco». Right-click anche sulle schede dei
  pannelli split.
- **Menu contestuali nuovi** (popup generico ancorato al puntatore):
  toolbar principale (Personalizza…, Ricerca rapida), outline
  (Vai alla riga, Copia nome, Aggiorna struttura), file browser
  (Apri, Nuovo file, Nuova cartella, Rinomina…, Elimina, Imposta come
  root, Mostra nel file manager), clipboard (Incolla, Copia, Rimuovi,
  Pulisci), risultati di ricerca progetto (Vai alla riga, Copia testo,
  Copia posizione, Copia tutto, Copia CSV, Sostituisci nel file),
  Project Manager (Apri, Rimuovi dal progetto, Copia percorso;
  lista persistente `project/files` con «+» per aggiungere),
  Include List (nuovo pannello laterale: Vai al file, Inserisci
  `\include`/`\input`/`\bibliography`, Aggiorna).
- **Toolbar principale**: default upstream esatto (`new open save
  save_all | find replace | undo redo | build run`), Run nel catalogo,
  Preview non più default-visible, Anteprima resta disponibile;
  ordine e separatori `"|"` persistiti e rispettati nel rendering;
  lista vuota → default upstream; dialogo Personalizza con ricerca,
  sezioni Nella barra/Disponibili, ↑/↓ riordino, aggiungi separatore,
  mostra/nascondi, ripristina. Catalogo esteso alle principali azioni
  statiche; i comandi con payload dinamico (profili, lingue, plugin)
  restano raggiungibili da menu/palette (fuori: upstream li elenca
  tutti, ma agganciarli a un pulsante richiede un payload per-azione
  che la lista persistita non codifica).
- Click dentro qualunque pannello modale non lo chiude più
  (`PanelPress` in 17 overlay + menu contestuali).

### Decisioni motivate (fuori)

- Header spreadsheet: rinomina colonna = edit della cella d'intestazione
  (già possibile), Elimina colonna = pulsante esistente; nessun menu
  contestuale aggiuntivo.
- Albero errori build: quickfix già disponibile come pulsante inline
  «Correggi» (equivalente funzionale del menu upstream).
- Alberi FTP/REST/DB dei plugin upstream: architettura OxiPad a pannelli
  dichiarativi diversa (nessun albero analogo); i comandi equivalenti
  esistono nei pannelli plugin.
- Pannello Git upstream e suo menu: superficie assente; è nel ciclo
  Zed (scheda Git) e rientrerà da lì con il suo menu contestuale.
- Menu contestuale nel menu Recenti (Pin/unpin per voce): le voci dei
  menu iced non ricevono right-press; il pin resta sulle schede.

## C. Preferenze e impostazioni — chiuse

- `view/lang_toolbar` default `false` in schema (effettivo, non solo nel
  getter prima irraggiungibile).
- File TOML invalido: copia `settings.toml.bak-corrupt` prima del reset,
  nota in status bar; niente più sovrascrittura silenziosa.
- «Line ending predefinito»: la PickList mostra la selezione corrente
  (nome visuale LF/CRLF/CR) e il set è idempotente.
- `ai/api_key`: migrazione automatica da `settings.toml` a
  `secrets.toml` al caricamento (con rimozione dal file principale);
  reset-to-defaults svuota anche il segreto.
- Toggle prima morti, ora effettivi: `file/autosave_to_backup`
  (usa `backup/` accanto a settings se nessuna directory è configurata),
  `languagetool/enabled` e `languagetool/auto_start` iniettati nel plugin
  e onorati dal builtin (niente avvio server se disattivo).
- Chiavi cablate: `build/trigger_on_edit_delay_ms` (debounce reale),
  `file_browser/follow_active_file` (gate del sync radice browser),
  `file/autobackup_max_total` (pruning `.autosave` più vecchi),
  `search/auto_refresh_results` (ricerca progetto live con debounce 250 ms).
- Sessione: con `restore_session` spento il file sessione viene rimosso
  a ogni salvataggio (niente resurrezioni stantie).
- Reset-to-defaults: azzera anche `code_formatter_settings.json`
  (profili build e sessione restano: sono dati utente, non preferenze).

### Decisioni motivate (fuori)

- Chiavi ereditate senza semantica verificabile in repo
  (`editor/fast_typing`, `file/prefetch_budget_mb`, `preview/enabled`,
  `view/tiling_edge_ratio`, `view/tiling_file_browser_only`,
  `window/geometry|state|fullscreen`,
  `file/autobackup_max_per_file` oltre il totale): restano nello schema
  per compatibilità di import QSettings; cablare un comportamento
  inventato violerebbe la regola «non inventare comportamenti».
- «Larghezza pannello laterale»: vive nella sessione (geometria), non in
  settings — scelta deliberata, il reset non la tocca.

## D. Non verificabile su questa macchina

- Build/LSP/run reali (latexmk/texlab/synctex assenti): il collaudo li
  salta esplicitamente (20 voci); da riverificare su macchina con TeX Live.
- Matrice IME IBus/Fcitx5 manuale e screen reader (bloccato da iced 0.14,
  già noto in `docs/status.md`).
- Smart-paste immagine LaTeX con clipboard reale (arboard): il percorso
  prompt→PNG→`\includegraphics` è coperto solo a compile-time qui
  (X11/Wayland clipboard non disponibile in test); verifica manuale
  consigliata su desktop reale.
