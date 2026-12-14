# Docking — decisione

> Stato: decisione registrata (2026-12-14), implementazione a step.
> Evidenza: audit del modello attuale, export UI upstream
> (`fixtures/ui/`), manuale upstream (`docs/manuali/MANUAL_EN.md`).

## Contesto

I pannelli laterali sono due colonne verticali (sinistra/destra) con
ordine persistente (`view/dock_order`) e trascinamento del titolo;
il pannello inferiore è una striscia a schede fissa e l'anteprima ha
una posizione dedicata (`view/preview_position`). Non esistono aree
superiore/inferiore per i pannelli laterali, gruppi a schede
(tabify) né finestre flottanti.

## Evidenza upstream (NotepadPQ/Qt)

- Documentato nel manuale: tutti i pannelli sono dock widget
  spostabili, ridimensionabili, staccabili in finestre flottanti e
  agganciabili trascinando la barra del titolo, su qualsiasi lato
  (`MANUAL_EN.md:841,496,1826`).
- Dimensioni/posizioni salvate in sessione (`:976-982`); default:
  File Browser a sinistra (`:844`), Build singolo dock in basso
  (`:870`), Struttura/Include a destra.
- Schede interne ai dock (Build, Cerca/Sostituisci, Git) sono
  contenuto, non tabify di dock.
- Nessuna evidenza in repo di stack a schede di dock (drag-to-merge),
  pulsanti di chiusura sui titoli o menu contestuali sui dock:
  sono obiettivi OxiPad dichiarati in `todo.md`, non parità provata.
- Splitting editor (tiling) è un sottosistema separato, già a parità.

## Decisione

1. **Modello**: 4 aree (`Left/Right/Top/Bottom`) × gruppi a schede
   sullo stesso modello dei pannelli esistenti (i 12 dock laterali +
   anteprima + i pannelli inferiori). Un pannello è sempre membro di
   esattamente un gruppo; chiuderlo toglie la visibilità, non
   l'appartenenza. L'area inferiore resta a tutta larghezza.
2. **Persistenza additiva**: nuovo campo layout con default serde
   derivati dai campi legacy (`docks_open`/`docks_right`/…), schema
   invariato finché la migrazione non è provata dai test; i campi
   legacy diventano mirror derivati. La sessione vecchia deve
   caricarsi lossless (ordine da `view/dock_order`, mirror da
   `view/left_side`, posizione anteprima da `view/preview_position`).
3. **Interazione**: riuso del pattern `TabDrag` già collaudato
   (soglia 6 px, `on_enter` per i target, overlay a strisce ai bordi,
   commit al rilascio). A differenza del drag attuale — che muta in
   tempo reale e salva a ogni passo — il nuovo drag **non muta
   durante il movimento**: commit una volta al rilascio, annullo con
   Esc/tasto destro/loss-focus ripristinando lo snapshot.
4. **Flottanti rimandati**: iced 0.14 richiederebbe la conversione a
   `daemon()` con view per-window-id. Il flottante in finestra
   (overlay posizionabile) è il passo intermedio eventuale; il
   doppio clic sul titolo resta zoom del gruppo.
5. **Contratti invariati**: etichette/scorciatoie di `fixtures/ui/`
   (`menubar.json`, `parity.tsv`) non cambiano in nessuno step.

## Conseguenze

- Positivo: aree superiore/inferiore, tabify con drag-to-merge,
  un'unica verità di layout in `session.json`, niente salvataggi
  a ogni passo di drag.
- Costi: `Panels` perde `Copy`; l'anteprima tabificata con i dock
  laterali perde la sua larghezza indipendente; le schede bottom
  condizionali (REST/LanguageTool/Ricerca) vanno riespresse come
  bit di visibilità più condizione di caricamento; nessun undo Esc
  dopo un commit live sugli hover (si mitiga col commit differito).
- `view/dock_order` e `view/preview_position` diventano input legacy
  di migrazione; `view/left_side` resta una preferenza di mirror
  applicata al render.

## Step di implementazione

1. Modello in `crates/oxi-session` (tipi area/gruppo, migrazione dai
   campi legacy, `normalize`, test round-trip e migrazione). Desktop
   invariato nel comportamento.
2. Desktop adotta il modello come fonte di verità, rendering invariato.
3. Rendering ad aree e gruppi a schede; anteprima come pannello.
4. Splitters per area/gruppo.
5. Drag transato (soglia, target, overlay, commit/annullo).
6. Cleanup mirror legacy, aggiornamento TODO/status.
