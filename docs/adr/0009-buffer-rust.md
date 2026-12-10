# 0009 — Buffer, offset e multicursore in Rust

- **Stato**: accettato
- **Data**: 2026-12-09
- **Decisori**: maintainer
- **Chiude**: D-03
- **Requisiti toccati**: P2, P3, P4, S7

## Decisione

1. **Unità interna**: byte UTF-8, in newtype (`ByteOffset`, `CharOffset`,
   `Utf16Offset`, `Point`). Mai `usize` nudi nelle API del buffer.
2. **Struttura**: piece table con:
   - dati originali immutabili, mmap per i file grandi;
   - un buffer di edit in memoria per le modifiche;
   - un indice righe/metriche incrementale (byte, caratteri, UTF-16).
   Non si copia il file da 1 GB in RAM.
3. **Undo**: albero di transazioni, una transazione per operazione
   multi-cursore; raggruppamento per tempo/tipo; nessuna pila globale.
4. **Multicursore**: una modifica produce una sola transazione atomica, con
   edit ordinati dal basso verso l'alto e merge delle selezioni sovrapposte.
5. **Modifiche esterne**: revisione monotona; un risultato calcolato su una
   revisione vecchia non viene applicato.

## Conseguenze

- `oxi-text` è il primo crate da scrivere; il frontend iced usa il buffer, non
  `text_editor` di iced, per l'editor completo.
- Il viewport mmap di `oxi-editor-view` resta utile per la sola lettura finché
  il buffer non è cablato.
- P4 si misura con 10.000 cursori e una modifica batch; obiettivo < 16 ms.

## Verifica

- `proptest`: qualunque sequenza edit/undo/redo riporta il buffer allo stato
  atteso; round-trip di offset byte/char/UTF-16.
- Benchmark 10.000 cursori su 100.000 righe.
- Test CRLF, UTF-8 multibyte, file troncato durante l'apertura.
