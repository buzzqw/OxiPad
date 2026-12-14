# Editor benchmark: OxiPad vs Geany, Gedit, Mousepad, Zed

> Measured: **2026-12-14**, Intel i7-1355U (12 threads), 32 GB RAM,
> CachyOS kernel 7.3.6-1 x86_64. Method: `tools/bench_editors.py`
> (median of 5 runs after one discarded warm-up run). Reproduce with:
>
> ```bash
> python3 tools/bench_editors.py --runs 5
> ```

## Set-up

- Each editor ran **isolated**: private `HOME` (fresh profile created by the
  warm-up run), no D-Bus session bus, on its own Xvfb display
  (1600×1000, **software rendering for everyone** — OxiPad falls back to
  tiny-skia, Zed uses its software path; this is not a real-GPU session).
- **Startup** = exec → first mapped window (20 ms `xdotool` poll).
  **Open** = exec → a window titled with the test file.
  **RSS** = sum of `VmRSS` over the editor's processes (children included)
  after a 2 s settle. **Idle CPU** = process CPU time over a 4 s idle
  window, as % of one core (tick resolution: ~0.25 % steps).
- Editors: OxiPad 1.0.30 (installed `fast` profile), Geany 2.1 (GTK 3),
  Gedit 51.1, Mousepad 0.7.0, Zed 1.31.0 (the `zeditor` launcher).

## Results (medians of 5)

| Editor | Startup (no file) | Open 3 MB `.tex` | RSS idle, no file | RSS idle, 3 MB | Idle CPU |
|---|---:|---:|---:|---:|---:|
| OxiPad | **0.15 s** | 0.27 s | 227 MB | 276 MB | 0.00 % |
| Geany | 0.30 s | 0.32 s | 160 MB | 172 MB | 0.25 % |
| Gedit | 0.25 s | 0.30 s | 152 MB | 178 MB | 0.25 % |
| Mousepad | 0.18 s | **0.25 s** | **123 MB** | **150 MB** | 0.00 % |
| Zed | — (see notes) | 0.28 s | 329 MB | 345 MB | 0.75 % |

The test file is `samples/OBSSv2.tex` (3 MB, 45 176 lines).

## Notes and limits

- **RSS here is `VmRSS`, not PSS/private memory**: shared library pages are
  counted in full for every process, which inflates the absolute numbers
  (hence ~120–330 MB even for small GTK editors). Read the column as a
  same-method comparison, not as "memory actually consumed".
- **Zed (no file)**: the empty-workspace window title did not match the
  poll pattern within the timeout, so no startup time is recorded; its
  RSS/CPU figures still come from the measured process family. With a
  file argument Zed started and titled the window normally (0.28 s).
- **Idle CPU** is at scheduler-tick resolution — 0.00 % vs 0.25 % is a
  single tick over the 4 s window, not a precise ranking.
- **Not measured**: typing latency and scrolling smoothness. OxiPad has
  its own instrumentation (`OXIPAD_UI_BENCH=1`, see `lexer.md`); the other
  editors expose no comparable counter, so no cross-editor number is
  claimed for input latency.
- Startup/open times are under Xvfb with cold-ish caches per run but a
  warmed profile; on a real GPU desktop (Wayland/X11 with compositing)
  absolute values will differ, mostly for the GPU-rendered editors.
