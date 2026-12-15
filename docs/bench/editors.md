# Editor benchmark: OxiPad vs Geany, Gedit, Mousepad, Zed

> Measured: **2026-12-14**, Intel i7-1355U (12 threads), 32 GB RAM,
> CachyOS kernel 7.3.6-1 x86_64. Method: `tools/bench_editors.py`
> (median of 5 runs under Xvfb, median of 3 on the live display;
> one discarded warm-up run each). Reproduce with:
>
> ```bash
> python3 tools/bench_editors.py --runs 5               # private Xvfb
> python3 tools/bench_editors.py --runs 3 --real-display # live desktop (shows windows)
> ```

## Set-up

- Each editor ran **isolated**: fresh per-editor `HOME` (profile created by
  the warm-up run), no D-Bus session bus.
- Xvfb runs use a private 1600×1000 display with **software rendering for
  everyone** (OxiPad's wgpu falls back to Mesa llvmpipe there — see the
  memory notes). Live runs use the real X11 display/GPU.
- **Startup** = exec → first mapped window (20 ms `xdotool` poll; the
  window maps before the first frame finishes drawing).
  **Open** = exec → a window titled with the test file.
  **PSS** = sum of `Pss` from `/proc/<pid>/smaps_rollup` over the editor's
  processes (children included) after a 2 s settle — shared pages counted
  proportionally.
  **Idle CPU** = process CPU time over a 4 s idle window, % of one core
  (tick resolution: ~0.25 % steps under Xvfb).
- Editors: OxiPad 1.0.31 (installed `fast` profile, mimalloc purge fix
  included), Geany 2.1 (GTK 3), Gedit 51.1, Mousepad 0.7.0,
  Zed 1.31.0 (the `zeditor` launcher). Test file: `samples/OBSSv2.tex`
  (3 MB, 45 176 lines).

## Results — Xvfb (medians of 5)

| Editor | Startup (no file) | Open 3 MB `.tex` | PSS idle, no file | PSS idle, 3 MB | Idle CPU |
|---|---:|---:|---:|---:|---:|
| OxiPad | **0.19 s** | 0.29 s | 148 MB | 190 MB | 0.00 % |
| Geany | 0.34 s | 0.32 s | 78 MB | 78 MB | 0.25 % |
| Gedit | 0.31 s | 0.33 s | 66 MB | 90 MB | 0.25 % |
| Mousepad | 0.23 s | **0.28 s** | **51 MB** | **77 MB** | 0.00 % |
| Zed | — (see notes) | 0.31 s | 281 MB | 293 MB | 0.75 % |

## Results — live display, GPU (medians of 3)

| Editor | Startup (no file) | Open 3 MB `.tex` | PSS idle, no file | PSS idle, 3 MB | Idle CPU |
|---|---:|---:|---:|---:|---:|
| OxiPad | **0.03 s** | 0.33 s | 83 MB | 106 MB | 0.00 % |
| Geany | 0.50 s | 0.51 s | 57 MB | 57 MB | 0.12 % |
| Gedit | 0.39 s | 0.40 s | 44 MB | 69 MB | 0.12 % |
| Mousepad | 0.32 s | 0.41 s | **31 MB** | 58 MB | 0.00 % |
| Zed | — (see notes) | 0.34 s | 218 MB | 229 MB | 1.62 % |

## Memory audit (why OxiPad looked heavy, and what was fixed)

A `smaps` breakdown of the running editor showed the private memory was
dominated by **`[anon:mimalloc]` — 67 MB on the real GPU session**:
Limbo (the Rust SQLite engine used by the database plugin) allocates
through mimalloc, which by default retains freed pages in its arena
instead of returning them to the OS. Setting
`MIMALLOC_PURGE_DELAY=0` as an experiment brought that arena to ~38 MB
(RSS 205→175 MB, PSS 158→128 MB). The fix is now in code:
`mimalloc_purge_immediately()` in `main.rs` calls
`mi_option_set(mi_option_purge_delay, 0)` at startup (the env var alone
is read too early), respecting an explicit user override; a unit test
pins the option value. After the fix, the same session measures
mimalloc ~40 MB and PSS ~130 MB.

Other findings from the audit, left as-is deliberately:

- **Xvfb inflates OxiPad**: with no GPU, wgpu selects Mesa llvmpipe,
  whose LLVM JIT alone accounts for ~33 MB PSS plus large anon buffers.
  The live-display column is the representative one for daily use.
- The editor's own binary pages (~18–32 MB touched) and ~28 threads
  (12 Tokio workers + wgpu) cost a few MB each; capping Tokio workers
  or forcing LTO in the `fast` profile were judged not worth the
  build/runtime risk for the saving.
- The glibc heap is ~5 MB on the real session (~24 MB in the Xvfb
  profile): startup transients, not a leak — RSS is flat at idle.

## Update (point 7): only the GPU's own Vulkan driver

A second `smaps` audit (real display, Intel N97, idle, fresh home) found
**libLLVM at 33–47 MB PSS** in a process that renders on the Intel GPU:
the Vulkan loader opens every installed driver to enumerate devices
(nouveau and lavapipe pull in LLVM) and wgpu also enumerates OpenGL
through EGL (Gallium). `select_gpu_drivers()` in `main.rs` now asks, when
a known GPU vendor (Intel, AMD, NVIDIA) and its Vulkan driver are present,
for Vulkan only (`WGPU_BACKEND=vulkan`) and for that vendor's drivers only
(`VK_LOADER_DRIVERS_SELECT`). It does nothing when the user set any of
those variables or `OXIPAD_GPU_PROBE_ALL`, or when no known GPU exists.

| Measure (N97) | Before | After |
|---|---:|---:|
| PSS idle, real display | 131.5 MB | **69.4 MB** |
| RSS with the 1 MB document, Xvfb bench | 236 MB | **76 MB** |
| Typing latency p50 / p95, real display | 9.4 / 12.7 ms | **6.0 / 11.7 ms** |
| Typing latency p50 / p99, Xvfb | 4.0 / 6.0 ms | **3.2 / 5.0 ms** |
| CPU while typing, Xvfb | 315 % | **104 %** |

Already lazy (checked by thread and mapping lists at idle): LSP,
terminal, PDF, the database plugin (Limbo), spell dictionaries and the
translation tables load on first use. What remains at idle is the
binary's own pages (~18–31 MB, `fast` profile without LTO), the Vulkan
driver (~9 MB) and the Rust heap (~38 MB: iced, fonts, settings). The
<60 MB target is not reached yet in the `fast` profile.

## Notes and limits

- **PSS on the live desktop favours the GTK editors**: pages of
  libgtk etc. are split among every running desktop process that maps
  them, so their *marginal* PSS is low; OxiPad's wgpu/Vulkan libraries
  are comparatively unshared. The Xvfb column has no such ecosystem
  effect but penalises OxiPad with llvmpipe. Read the two together.
- An earlier run reported `VmRSS` sums (120–330 MB); PSS supersedes it:
  VmRSS counts shared pages in full for every process.
- **Zed (no file)**: the empty-workspace window title does not match the
  poll pattern, so no startup time is recorded in either mode; its
  PSS/CPU figures still come from the measured process family. With a
  file argument Zed starts and titles the window normally.
- **Idle CPU** is at scheduler-tick resolution.
- **Not measured**: typing latency and scrolling smoothness. OxiPad has
  its own instrumentation (`OXIPAD_UI_BENCH=1`, see `lexer.md`); the
  other editors expose no comparable counter, so no cross-editor number
  is claimed for input latency.
- Geany's PSS is identical with and without the 3 MB file in both modes
  (its file pages are largely file-backed/shared in these samples).
