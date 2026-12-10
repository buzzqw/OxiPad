# 0011 — Nome del nuovo editor: OxiPad

- **Stato**: accettato
- **Data**: 2026-12-09
- **Decisori**: maintainer

## Decisione

Il nuovo editor in Rust si chiama **OxiPad**. NotePadPQ 2.3.0 resta il nome
dell'oracolo Python nel repository; MIRAGGIO resta il nome del programma di
porting, non del prodotto desktop.

## Conseguenze

- Titolo finestra, splash, packaging e manuali della 3.0 usano OxiPad.
- I crate interni mantengono temporaneamente il prefisso `oxi-` per non
  interrompere workspace, binding e CI. Un rename `oxi-* → oxi-*` è un commit
  meccanico separato, da fare quando il core è stabile.
- Il repository e la licenza restano gli stessi.

## Verifica

- La finestra `oxi-desktop` mostra `OxiPad`.
- `docs/stato.md` e README del desktop usano OxiPad per il prodotto nuovo.
