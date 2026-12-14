# 0020 — Pila dei dialoghi modali come elenco unico sopra i campi esistenti

- **Stato**: accettato
- **Data**: 2026-12-14
- **Decisori**: maintainer
- **Requisiti toccati**: A-03, X-2 (`claude-oxipad.md`)

## Contesto

Ogni dialogo dello `State` ha un proprio campo: 51 dialoghi, tra
`Option<…>` (Stampa, Aiuto, Git…) e `bool` (Preferenze, Ordina…).
Tre punti dovevano elencarli tutti, ognuno a mano:

- `dialog_open()`, un `||` di 51 condizioni, che blocca le scorciatoie
  sotto un dialogo;
- il gestore di Esc in `update_inner`, con una macro che chiudeva **tutti**
  i dialoghi aperti in un colpo e una dozzina di casi a parte, sparsi
  nel gestore dei tasti;
- la `view`, che disegnava i dialoghi in un ordine fisso: un dialogo
  aperto da un altro poteva finire sotto (X-2: Stampa sopra Ordina, il
  selettore della lingua dietro le Preferenze, corretto spostando righe).

Gli elenchi non coincidevano: Esc non chiudeva i quattro dialoghi di Git,
né quello della risposta AI della compilazione.

Sostituire i 51 campi con un `Vec<Modal>` che contiene i dati dei dialoghi
toccherebbe centinaia di punti di apertura e di lettura (ADR 0018, regola
3 di `AGENTS.md`).

## Opzioni

| Opzione | Pro | Contro |
|---|---|---|
| `Vec<Modal>` con i dati dentro | Uno stato solo, impossibile dimenticare un dialogo | Riscrive ogni dialogo; centinaia di punti |
| **`enum Modal` senza dati + ordine di apertura** | I campi restano; tre `match` esaustivi in un file | Il campo e la variante vanno tenuti allineati a mano |
| Lasciare com'è | Nessun costo | Esc chiude tutto; ordine di disegno fisso |

## Decisione

`app/modals.rs` definisce `enum Modal` (una variante per dialogo) e, su
`State`, tre `match` esaustivi:

- `modal_is_open(m)`: legge il campo del dialogo;
- `close_modal(m)`: fa quello che fa il suo «Annulla» (Preferenze
  ripristinano, REST e BibTeX passano dal loro `update`, l'assegnazione
  scorciatoie restituisce le scorciatoie salvate);
- `modal_view(m)`: lo disegna.

`State::modal_order` ricorda l'ordine di apertura: `update()` chiama
`sync_modals()` dopo ogni messaggio, che toglie i chiusi e accoda i nuovi.
`open_modals()` aggiunge in coda gli aperti che `update` non ha visto
(azioni chiamate direttamente nei test), così la `view` non dipende dalla
sincronizzazione.

Di conseguenza:

- Esc chiude solo `top_modal()`, e la tastiera torna all'editor solo se
  sotto non resta un altro dialogo;
- la `view` disegna i dialoghi nell'ordine di apertura, sopra palette,
  completamento e anteprima matematica, sotto i menu;
- `dialog_open()` è `Modal::ALL.iter().any(…)`;
- i tasti del Confronto vanno al Confronto solo se è in cima.

Un dialogo nuovo che non dichiara come si chiude o si disegna non compila.
Il test `every_modal_is_listed_once` controlla che `Modal::ALL` non abbia
doppioni.

## Conseguenze

- Il «BibTeX Wizard» è una sequenza di `Prompt`: è la variante `Prompt`,
  e chiuderlo chiude anche la bozza.
- Barre e pannelli non modali (cerca, palette, Vai a, ricerca nei file)
  restano fuori dalla pila e si chiudono con Esc solo se non c'è un
  dialogo.
- Test: `escape_closes_only_the_top_dialog` (Stampa poi Ordina: la pila è
  `[Print, Sort]`, il primo Esc chiude solo Ordina; Esc chiude «Scarta
  modifiche» di Git).
- Il passo successivo, se servirà, è spostare i dati dentro le varianti
  un dialogo alla volta, insieme alla fase 2 di A-04.
