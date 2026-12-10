# Refactoring righe visuali (word wrap)

> Stato: implementati indice, rendering, click, selezione, highlight, navigazione verticale e wrap a parole.
> Fatto: spazio di fine riga nascosto. Restano solo rifiniture minori.

## Obiettivo

Passare dal modello attuale `1 riga logica = 1 riga visuale` a un modello
esplicito in cui ogni riga logica può occupare più righe visuali quando
`editor/word_wrap` è attivo.

## Vincoli

- Non degradare il percorso senza wrap (default).
- Mantenere offset byte, colonne UTF-16 e selezione invariati nel modello dati.
- Non introdurre allocazioni O(documento) per tasto nel percorso non-wrapped.
- Tenere separati: scroll verticale (righe visuali), scroll orizzontale
  (colonne), gutter, selezione, cursore e click.

## Struttura dati proposta in `Editor`

```text
word_wrap: bool
wrap_width: Cell<usize>          // 0 = disattivato
wrap_prefix: RefCell<Vec<u64>>   // len = line_starts.len() + 1
wrap_dirty: Cell<bool>
```

`wrap_prefix[i]` = numero di righe visuali prima della riga logica `i`.
`wrap_prefix[line_starts.len()]` = totale righe visuali.

## Algoritmo di wrap

Prima iterazione: wrap a colonne fisse (hard wrap) usando la colonna di
visualizzazione (tab espansi). In seguito: wrap a parole spezzando sull'ultimo
spazio prima di `wrap_width`.

Per ogni riga logica:

```text
display_width = display_column(line, line_end)
rows = max(1, ceil((display_width + 1) / wrap_width))
```

Attenzione: una riga vuota ha comunque 1 riga visuale.

## Metodi da aggiungere

```text
set_word_wrap(enabled)
word_wrap() -> bool
set_wrap_width(columns)
ensure_wrap_index()
visual_line_count() -> u64
visual_row_for_line(logical) -> u64
line_at_visual_row(visual) -> (logical, row_in_line)
row_in_line_for_column(logical, display_column) -> usize
```

## Punti da modificare

1. **Viewport**
   - `set_viewport(rows, columns)` deve aggiornare `wrap_width`.
   - `max_top_line` e `ensure_cursor_visible` devono ragionare in righe visuali.

2. **Scroll**
   - `scroll(lines)` opera su righe visuali.
   - PageUp/PageDown e `ensure_cursor_visible` usano `visual_row_for_line`.

3. **Mouse**
   - `cell_at(x, y)` mappa `y` → `(riga logica, riga visuale interna)` e poi
     calcola la colonna.

4. **Rendering**
   - Il loop di `view.rs` itera righe visuali, non logiche.
   - Gutter: numero riga solo sulla prima riga visuale; righe continuazione vuote.
   - Selezione: calcolare intersezione tra selezione logica e singola riga visuale.
   - Cursore: calcolare la riga visuale della posizione del cursore.
   - Highlight: per ogni riga visuale chiamare una variante di `styled_runs`
     che limita il segmento a `[row_start_col, row_end_col)`.

5. **Test**
   - Helper di wrap: righe vuote, tab, multibyte, CRLF, `wrap_width=0`.
   - Differenziale senza wrap: tutti i test esistenti devono restare verdi.
   - Con wrap: click su seconda riga visuale, Su/Giù tra righe visuali,
     PageDown, selezione a cavallo di una riga wrappata.

## Rischi

- `top_line` oggi è logico: va reinterpretato come riga visuale quando wrap è
  attivo, oppure affiancato da `top_visual`.
- `styled_runs` e `visible_segment` assumono una sola riga visuale per riga
  logica.
- L'indice wrap va invalidato a ogni modifica ma ricostruito lazy, non a ogni
  tasto quando il wrap è disattivato.

## Ordine di implementazione consigliato

1. Helper wrap + test unitari.
2. Rendering solo testo (senza highlight) in modalità wrap.
3. Scroll/mouse/cursore.
4. Selezione.
5. Highlight per righe visuali.
6. Wrap a parole invece che a colonne fisse.
