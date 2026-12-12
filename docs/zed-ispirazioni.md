# Ispirazioni da Zed — documento ciclico

> Ciclo 3, 2026-12-12. Metodo e filtri invariati (vedi storia git):
> meccanismi/formati di Zed (GPL-3.0) reimplementati clean-room in
> Apache-2.0, fedeli allo spirito NotePadPQ (singolo utente, offline,
> finestra singola, niente collaborazione/cloud/telemetria/IA).
> **Nessuna voce azionabile aperta**: restano solo rimandi con decisione
> motivata e voci fuori spirito.
>
> Nota 2026-12-12: la chiusura di U12/U13 (dialoghi Strumenti) usa solo
> widget iced e codice in-tree; non introduce nuovi meccanismi Zed e non
> cambia i rimandi sotto.

## Implementato nei cicli 1–2

- **Nucleo**: indice righe incrementale in `oxi-text` (splice per edit,
  niente `text()` completo in `apply()`) e in `oxi-editor`
  (`refresh_from` con splice di testo+line_starts); wrap incrementale
  per righe sporche; undo raggruppato 300 ms con barriere; colonna
  obiettivo già presente.
- **Navigazione**: scorer fuzzy (`oxi-fuzzy`) in palette e Vai-a;
  breadcrumbs toggleabili con salto; preselezione simbolo corrente
  nell'outline; simboli workspace LSP one-shot fusi nel Vai-a;
  definizioni/riferimenti con popup di scelta (salto diretto se unico);
  hint «installa il server LSP» sugli errori di avvio.
- **LSP**: code actions in lista con popup (mai auto-apply; comandi
  client-only dichiarati non eseguibili dal client one-shot);
  diagnostiche build/LSP come squiggle ancorati per (riga, colonna)
  ricalcolati sul testo corrente; `.editorconfig` per-tab;
  `tasks.json` interop Zed nel chooser attività.
- **Editor**: Ctrl+←/→ parola, Ctrl+Backspace/Delete, Shift+Tab,
  Tab-indenta, Esc multicursore, Insert/overwrite, Enter con graffe;
  snippet con mirror/nesting/escape e variabili popolate.
- **Workspace**: scheda Git (sezioni staged/worktree/untracked,
  stage/unstage per file, menu branca con checkout guardato e nuova
  branca, blame esteso sha/data/oggetto + riga corrente in status bar);
  zoom pannello e doppio-click splitter = reset; toast con azione,
  dedup e auto-hide; tab Benvenuto al primissimo avvio (apri/nuovo/
  recenti/tema/preferenze, niente wizard); ricerca progetto con toggle
  regex/parola-intera, cronologia query e auto-refresh (debounce);
  terminale con resize PTY reale e link `file:riga` apribili.
- **Config/temi**: `settings.toml` apribile nell'editor con reload a
  cambio mtime e report chiavi sconosciute; token tema con `bg`,
  grassetto e corsivo (parse + rendering span nel canvas, retrocompatibile);
  anteprima campione nell'editor temi; modo «segui tema di sistema»
  (gsettings, fallback al tema salvato).
- **Aggiornamento**: controllo su richiesta, download con progresso,
  verifica dimensione e SHA-256 se pubblicato, backup `oxipad.bak`,
  «installa e riavvia» (salva sessione, spawn, exit). Nessun polling.

## Rimandati (decisione motivata, non gap silenziosi)

- **Server LSP persistenti + auto-download**: riorganizza il client da
  one-shot a sessioni lunghe e introduce fiducia di supply-chain nella
  rete; merita un ADR dedicato. Lo stato attuale (one-shot + probe+hint
  + code actions/simboli one-shot) copre l'uso LaTeX del target.
- **Alberi di sintassi persistenti stile tree-sitter**: il lexer
  per-finestra attuale è token-identico a Pygments su 33 linguaggi +
  LaTeX/Markdown/Typst; sostituire il motore è churn senza misura di
  bisogno sul target.
- **Cache righe formattate** (layout once/paint many): prima va misurato
  su file reali se il ridisegno è il collo di bottiglia del frame;
  l'indice righe incrementale ha già tolto il costo dominante.
- **Font fallback stack / metriche reali**: la griglia monospace regge
  per i linguaggi target; serve una misura su CJK/emoji prima di
  cambiare il modello di geometria (caret/wrap/selezioni).
- **Colori ANSI nel terminale + sessioni multiple**: il pannello è un
  pipe testuale con PTY viva (resize/link già presenti); un emulatore
  completo è un sottosistema a sé (L), fuori dal target editoriale.
- **Keymap su file con contesti/unbind**: il dispatch è già
  centralizzato nei menu per le voci; resta da consolidare la parte
  editor-internal prima di esporre un formato utente (M–L).
- **Staging per-hunk dal gutter**: serve un modello diff/hunk nuovo (L);
  lo stage per file della scheda Git copre il caso comune.

## Fuori spirito (decisione permanente)

Collaborazione/multiplayer e relative primitive (CRDT, UndoMap, undo
selettivo), sync cloud, telemetria (anche nelle richieste update:
nessun ID, UA fisso `oxipad`), pannello agente IA, marketplace
estensioni, dock mobili tra i lati, multibuffer per i risultati di
ricerca, auto-aggiornamento silenzioso/polling di default.
