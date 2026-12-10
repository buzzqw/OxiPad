# 0013 — Menubar nativa di OxiPad al posto del dump 2.3.0

- **Stato**: accettato
- **Data**: 2026-12-10
- **Decisori**: maintainer ("il menu di OxiPad fa schifo: miglioralo o rifallo")
- **Supera**: la scelta U3 "menubar 2.3.0 fedele" (`fixtures/ui/menubar.json`)

## Contesto

La menubar di OxiPad era il dump della `QMenuBar` di NotePadPQ 2.3.0: 13 menu,
494 voci. Solo ~20 erano collegate; tutte le altre scrivevano "Azione non
ancora collegata" nella statusbar. In più: etichette rovinate dall'export
(`Build  Terminal Panel`, `No results found for ""`, `About Qt`, `PayPal`,
`○ Fallback Python LaTeX attivo`), menu `Windows` vuoto, spunte congelate allo
stato Qt, scorciatoie mostrate diverse da quelle reali, posizione delle tendine
sbagliata quando il menu LaTeX era nascosto, nessuna navigazione da tastiera.

## Decisione

- La menubar è un **modello Rust dichiarativo** (`oxi-desktop/src/menu.rs`)
  ricostruito dallo stato a ogni frame. Ogni voce è un'`Action` eseguibile;
  niente voci "in arrivo".
- Le **scorciatoie** sono definite solo nelle voci di menu e il dispatcher da
  tastiera le legge da lì: ciò che è mostrato è ciò che funziona. Un test
  verifica che non ci siano collisioni.
- La **palette comandi** elenca le stesse voci (percorso `Menu › Voce`), non
  più `fixtures/ui/actions.json`.
- Etichette in italiano, come il resto dell'interfaccia OxiPad.
- Menu contestuale `LaTeX` / `Markdown` secondo il linguaggio del documento
  attivo; menu `Plugin` generato dai plugin caricati; `Finestre` con i
  documenti aperti.
- `fixtures/ui/menubar.json` e `actions.json` restano come riferimento storico
  ma non sono più compilati nel binario.

## Conseguenze

- Le funzioni della 2.3.0 non ancora portate non compaiono nel menu: la lista
  dei mancanti è in `docs/analisi/menu.md` e si aggiunge una voce quando la
  funzione esiste.
- `iced::Shadow` non si usa nei menu/overlay: con il renderer tiny-skia viene
  disegnata sopra il riquadro e lo scurisce. Si usa un livello d'ombra finto.

- Aspetto ripreso da NotePadPQ (Qt Fusion): barra piatta, angoli vivi,
  evidenziazione `#308cc6`, caselle e radio nella colonna di sinistra.

## Come si verifica

`cargo test -p oxi-desktop`: `menu_audit` esegue ogni voce di menu con un
mini-runtime e ne verifica l'effetto (vedi `docs/analisi/menu.md` §4), più
`menu::tests`, `menu_view::tests`, `textops::tests`; screenshot manuali su Xvfb
(`OXIPAD_HOME` isolato).

## Come si annullerebbe

Ripristinare il caricamento di `menubar.json` in `main.rs` (git history); il
modello `menu.rs` è indipendente e si può rimuovere.
