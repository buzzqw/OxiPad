# Latenza di digitazione end-to-end

> Misura del **2026-12-10** su Intel i7-1355U (12 thread), Xvfb 1400×900,
> renderer **iced 0.14 tiny-skia** (software, niente GPU/DRI3), profilo
> `fast`, rustc 1.97.1. Macchina condivisa con altre build: i valori assoluti
> sono un limite superiore, i confronti A/B sono stati alternati e ripetuti.
> Commit di partenza `aa76cc0`; la branch di lavoro è `agent/perf-20261210`.

## Perché serve

Il benchmark P2 (`OXIPAD_P2_BENCH=1`) misura solo `update` (p50 1,46 ms in
`fast`, 0,47 ms in `release`) e non `view()`, layout, disegno o present. La
richiesta aperta del maintainer («digitazione lenta», tasto→lettera) non era
mai stata misurata end-to-end. Questo documento colma il vuoto, elenca i
sospetti verificati e le ottimizzazioni **applicate solo quando misurate**.

## Metodo

### Strumentazione nell'app

Con `OXIPAD_UI_BENCH=1` (nessun effetto quando la variabile è assente) il
crate `oxi-editor` espone un piccolo modulo `bench`; `oxi-desktop` lo chiama
nei punti caldi. Il file `OXIPAD_UI_BENCH_OUT` riceve una riga CSV per tasto:

| campo | significato |
|---|---|
| `latency_ms` | `Msg::Editor(Key)` → fine `draw` del canvas editor nello stesso frame |
| `update_ms` | tempo dell'`update` del tasto (incluso `Editor::handle`) |
| `view_ms` | costruzione dell'albero widget (`view_inner`) |
| `draw_ms` | costruzione della geometria del canvas editor (incluse evidenziazione e shaping) |
| `minimap_ms` | disegno della minimappa (attribuito al frame, canvas successivo all'editor) |
| `menus_ms` | `State::menus()` (contesto + `menu::build`) |
| `menus_builds` | quante volte la menubar è stata davvero costruita |
| `outline_refreshes` | ricalcoli effettivi dell'outline (non cache hit) |
| `preview_refreshes` | ricalcoli effettivi dell'anteprima Markdown |
| `mouse_events` | eventi `CursorMoved` grezzi visti dal listener |

`latency_ms` comprende update, view, layout e i widget disegnati prima
dell'editor; **non** comprende la rasterizzazione/present finale né i widget
disegnati dopo l'editor (scrollbar, minimappa, statusbar). iced 0.14 non
espone il tempo del compositor: è il limite principale della misura (vedi
«Prossimi passi»).

### Harness

`tools/bench/bench_ui_latency.py`:

1. avvia un display `Xvfb` dedicato e un `OXIPAD_HOME` temporaneo (mai
   `~/.config/oxipad`), con `session.json` che apre i pannelli dello scenario;
2. crea un LaTeX deterministico da **1 MiB** (52.429 righe) e lo apre con
   `target/fast/oxipad`;
3. `xdotool windowfocus`, clic nell'editor, `ctrl+End` (cursore in fondo,
   come il P2), 30 tasti di warmup;
4. inietta N tasti `a` **sincronizzando un tasto per frame**: dopo ogni tasto
   attende la riga CSV, così non si accavallano frame né si perdono campioni;
5. legge il CSV e riporta p50/p95/p99/max (mediana fra run ripetuti).

Scenari: `base` (pannello File), `outline` (Outline aperto), `preview`
(anteprima a destra), `minimap` (minimappa attiva). `--cursor click` lascia il
cursore in alto per confrontare il costo dell'evidenziazione.

```bash
python3 tools/bench/bench_ui_latency.py --binary target/fast/oxipad \
    --scenario base --keys 150 --warmup 30 --interval-ms 10
python3 tools/bench/bench_ui_latency.py --scenario all --keys 120
python3 tools/bench/bench_ui_latency.py --scenario outline \
    --json-out /tmp/outline.json
```

## Risultati finali

Mediane di run ripetuti (tra parentesi i run): p50/p95/p99/max in ms.

| Scenario | run | tasto→draw p50 | p95 | p99 | max | update | view | draw | altro |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `base` (cursore in fondo) | 2 | **2,39** | 5,31 | 6,33 | 6,98 | 1,86 | 0,21 | 0,07 | menubar 0,14 |
| `preview` | 1 | 2,34 | 4,20 | 4,83 | 5,11 | 1,80 | 0,24 | 0,07 | — |
| `minimap` | 1 | 2,34 | 4,17 | 4,73 | 4,79 | 1,81 | 0,22 | 0,07 | minimappa 0,18 |
| `outline` + debounce | 2 | **8,44** | 11,67 | 13,66 | 14,31 | 1,73 | 2,75 | 0,09 | outline 1 |
| `outline` senza debounce | 1 | **30,93** | 35,26 | 48,07 | 59,54 | 24,05 | 2,84 | 0,09 | outline 121 |

Lettura: con il cursore in fondo al documento la digitazione costa **~2,4 ms
al p50** e **~5,3 ms al p95** di lavoro CPU fino alla geometria dell'editor;
il resto del frame (rasterizzazione/present) non è misurato. Con il pannello
Outline aperto il costo sale a 8,4 ms per via della `view` che ricostruisce
l'elenco (il documento sintetico ha ~87.000 sezioni: caso estremo).

## Sospetti: confermati e smentiti

| Sospetto | Esito |
|---|---|
| `state.menus()` ricostruito a ogni frame | **Confermato come lavoro, smentito come collo di bottiglia.** `menu::build` costa 0,11–0,22 ms (p50) per frame: su 2,4 ms totali è il 5–9%. Una cache per `Context` è stata provata in A/B: nessun guadagno end-to-end misurabile (5,73 vs 5,76 ms p50; differenza dentro il rumore), quindi **non è stata mantenuta**. |
| Refresh outline a ogni tasto senza debounce | **Confermato, ma solo con il pannello Outline aperto.** `refresh_outline` ricostruisce `LatexIndex` sull'intero MiB: update 24,05 ms/tasto. Con debounce 200 ms: update 1,73 ms (−93%), latenza 30,93 → 8,44 ms. |
| Refresh anteprima a ogni tasto | **Non misurabile su LaTeX:** `refresh_markdown` su `.tex` produce una lista vuota (costo ~0). Su Markdown parserebbe l'intero documento: il debounce è lo stesso, ma la misura su `.md` resta da fare. |
| Minimappa | **Smentito:** 0,18 ms p50, fuori dal percorso del tasto (disegnata dopo l'editor). |
| `listen_raw` per ogni movimento del mouse | **Smentito sul percorso di digitazione:** 0 eventi mouse per tasto durante la digitazione; con jitter forzato (+1 px per tasto) i 363 eventi grezzi non hanno cambiato la latenza oltre il rumore. Nessuna modifica applicata. |
| Renderer tiny-skia a finestra intera | **Parzialmente confermato ma non isolato.** Il `draw` del canvas editor era il componente più grande (3,58 ms p50) e la causa non era il paint ma l'**invalidazione totale dell'highlighter a ogni edit** (vedi sotto). Il present del compositor non è esposto da iced 0.14 e non è misurato. |

### La causa principale trovata

`Editor::refresh()` chiamava `Highlighter::invalidate()` a ogni modifica:
buttava via la finestra di stile e **tutti** i checkpoint LaTeX. Al frame
successivo l'highlighter rileggeva lo stato dal checkpoint 0 fino alla riga
visibile: in cima al documento ~0,04 ms, in fondo a 1 MiB ~1,9–3,5 ms. Per
questo la digitazione sembrava lenta solo nei documenti grandi e lontano
dall'inizio.

Ottimizzazione applicata (`editor.rs` + `highlight.rs`): `Editor::replace`
chiama `Highlighter::invalidate_from(start)`, che conserva i checkpoint e la
finestra di stile **precedenti all'edit** e scarta solo quelli a valle. Il
percorso undo/redo resta a invalidazione totale. Un test differenziale
(`latex_incremental_styles_match_a_fresh_editor`) verifica che gli stili dopo
un edit coincidano con quelli di un editor ricostruito da zero, in tre
posizioni (inizio, metà, fondo).

| Base 1 MiB, cursore in fondo | prima | dopo | Δ |
|---|---:|---:|---:|
| tasto→draw p50 | 6,04 ms | **2,39 ms** | −61% |
| tasto→draw p95 | 11,24 ms | **5,31 ms** | −53% |
| `draw` editor p50 | 3,58 ms | **0,07 ms** | −98% |

Con il cursore in alto la latenza era già 2,25 ms: dopo la correzione inizio e
fondo del documento hanno lo stesso costo. Nell'Outline la latenza scende da
11,94 a 8,44 ms (il refresh era già stato tolto dal debounce).

## Ottimizzazioni applicate

1. **Highlighter incrementale** (`crates/oxi-editor/src/{editor,highlight}.rs`):
   invalidazione solo dal punto dell'edit; test differenziale dedicato.
2. **Debounce outline/anteprima** (`crates/oxi-desktop/src/main.rs`): dopo un
   edit di contenuto parte un timer di 200 ms con generazione; un tasto nuovo
   invalida il timer precedente. Il ricalcolo avviene una sola volta, a
   tastiera ferma. I percorsi non di digitazione (apertura, cambio tab, azioni
   di menu) restano immediati. Non si ricalcola più su clic/drag o movimenti
   del cursore: solo quando la `revision` del testo cambia.
3. **Strumentazione** (`crates/oxi-editor/src/bench.rs`, punti in
   `oxi-desktop`): attiva solo con `OXIPAD_UI_BENCH=1`.

Scartate dopo misura: cache della menubar, filtro dei `CursorMoved`, cap o
virtualizzazione dell'outline (cambierebbe la funzionalità).

## Prossimi passi (stime, non misure)

1. **Present/rasterizzazione**: è l'unica parte del frame non coperta. Servirebbe
   un `Compositor`/renderer strumentato o un osservatore X11 `XDamage` che
   registri quando i pixel arrivano a schermo. Senza questo dato non si può
   dire se la «lettera» percepita sia limitata dal present di tiny-skia.
2. **Outline**: la `view` costruisce un elemento per ogni sezione
   (`outline_view`), anche fuori dallo scroll. Sul documento sintetico sono
   ~87.000 widget → 2,8 ms di view per frame. Virtualizzare la lista o
   limitarla con un avviso «altre N sezioni» richiede una scelta di prodotto;
   non è stata fatta.
3. **Markdown**: misurare `preview` su un `.md` da 1 MiB. Il debounce c'è già;
   manca il numero che dimostri il guadagno (atteso: parsing completo rimosso
   dal percorso del tasto).
4. **Testo**: `Editor::refresh` ricostruisce ancora `String` e `line_starts`
   (1 MiB + 52k righe) a ogni tasto: è dentro gli 1,8 ms di `update`. Una
   struttura incrementale è più invasiva e va progettata a parte.
5. **Release**: l'harness accetta qualsiasi binario (`--binary
   target/release/oxipad`); i numeri `release` (LTO) non sono stati raccolti
   qui per non bloccare la macchina condivisa.

## Limiti della misura

- Xvfb, nessuna GPU/DRI3: il present software può essere più lento o più
  veloce di un desktop reale.
- Macchina condivisa: run alternati e mediane; i picchi p99 risentono delle
  build parallele.
- Documento sintetico: 1 MiB, una `\section` ogni 6 righe. È volutamente
  estremo per l'Outline; per l'editor è testo LaTeX ripetitivo e regolare.
- Il campione parte quando `update` riceve il tasto: non include la coda X11
  fra `xdotool` e winit, che è la stessa per tutti gli scenari.
- La misura è sul profilo `fast`; `release` può essere ~3× più veloce
  nell'update (dato P2) ma non è stato rimisurato end-to-end.
