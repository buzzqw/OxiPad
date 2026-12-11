# Benchmark UI: iced vs GPUI

> Misura del 2026-12-09 su REF-NOW locale: Intel ADL-N + llvmpipe (Vulkan
> software), Xvfb 1600×1000, **senza DRI3**. Non è una misura su GPU reale.

## Metodo

Due app equivalenti in `tools/bench/frameworks/`:

- mmap dello stesso file, righe fisse da 64 byte;
- finestra 1200×800, 50 righe visibili, una `text`/`div` per riga;
- 200 salti di 1.234.567 righe, un salto ogni 16 ms;
- righe uniche (`00000000 ...`) per evitare cache di layout;
- prima frame, latenza richiesta→frame, RSS, tempo totale.

I file sono generati da `gen_data.py`: 100.000 righe (6,4 MB), 1 GB, 2 GB, 4 GB.
Il viewport usa mmap: la dimensione del file non viene caricata in RAM.

## Risultati

| File | Toolkit | Prima frame | p50 | p95 | max | RSS | 200 salti |
|---|---|---|---:|---:|---:|---:|---:|
| 100k righe | iced 0.14 | 107 ms | 0,00 ms | 0,00 ms | 1,79 ms | 149 MB | **3,30 s** |
| 100k righe | GPUI | 168 ms | 28,2 ms | 31,6 ms | 38,5 ms | 172 MB | 9,77 s |
| 1 GB | iced 0.14 | 105 ms | 0,00 ms | 1,56 ms | 2,59 ms | 152 MB | **3,30 s** |
| 1 GB | GPUI | 149 ms | 28,7 ms | 36,0 ms | 38,1 ms | 177 MB | 9,76 s |
| 2 GB | iced 0.14 | 136 ms | 0,00 ms | 0,00 ms | 1,47 ms | 157 MB | **3,33 s** |
| 2 GB | GPUI | 169 ms | 28,3 ms | 32,9 ms | 37,5 ms | 177 MB | 9,77 s |
| 4 GB | iced 0.14 | 132 ms | 0,00 ms | 1,99 ms | 2,44 ms | 199 MB | **3,33 s** |
| 4 GB | GPUI | 172 ms | 28,2 ms | 32,5 ms | 39,8 ms | 223 MB | 9,78 s |

200 frame in 3,3 s = **16,5 ms/frame** (60 fps). GPUI 200 frame in 9,8 s =
**49 ms/frame** (~20 fps). Il p50 iced a 0,00 ms significa che il frame
successivo al `view` arriva nello stesso tick: il lavoro di layout è sotto la
risoluzione del cronometro, non che i frame vengano saltati — i 200 frame sono
stati tutti emessi.

## Costo di costruzione

| | iced 0.14 | GPUI (gpui-pre 0.3.16) |
|---|---|---|
| Toolchain | Rust stabile | **nightly** (`std::mem::DropGuard`) |
| Binario release | 6,9 MB | 36 MB |
| API | rilasciata | snapshot pre-rilascio |
| Licenza | MIT | Apache-2.0 |

## Lettura

In questo ambiente **iced vince nettamente** su latenza, frame rate, RAM,
dimensione e stabilità della toolchain. La dimensione del file non cambia il
costo di scroll in nessuno dei due: conta il viewport, non il file.

Il limite principale della misura è l'assenza di DRI3/GPU reale: GPUI è
progettato per GPU e su hardware vero i numeri assoluti possono cambiare. Non
cambia però il costo di toolchain (nightly + pre-release) né il fatto che iced
resti sotto i 16 ms anche in software.

## Riproduzione

Vedi `tools/bench/frameworks/README.md`. I risultati grezzi sono stati prodotti
con le app in quella cartella, non con un editor completo.
