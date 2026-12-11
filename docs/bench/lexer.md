# LaTeX lexer benchmark

> Measured: **2026-12-11**, release profile, this machine
> (Intel N97). Method: `crates/oxi-latex-lexer/examples/bench.rs`
> styles the whole file in 256 KiB chunks (the production call
> pattern), best of 5 runs.

```bash
cargo run --release --example bench -p oxi-latex-lexer -- samples/OBSSv2.tex
cargo run --release --example bench -p oxi-latex-lexer -- samples/SADE.tex
```

## Results

| Input | Size | Time (best of 5) | Throughput |
|---|---:|---:|---:|
| `samples/OBSSv2.tex` | 3.0 MB | **11.5–11.6 ms** | ~261 MB/s |
| `samples/SADE.tex` (denser markup) | 3.0 MB (padded) | **18.7 ms** | ~160 MB/s |

Historical reference points (2026-12-10 session, `docs/storico/stato-2026-12-11.md`):
Rust core 7.1 ms / binding 8.5 ms per 3 MB on the i7-1355U;
the frozen C++ lexer 5.3 ms; the Python reference implementation
operates at ~5 MB/s on the same class of input (≈600 ms per 3 MB).

## Notes

- The hot path allocates no strings for ordinary environments:
  `environment_token_any` classifies math/verbatim names in place;
  only starred names allocate. Command-table lookups are binary
  searches over sorted static tables (`oxi-latex-commands`).
- The lexer is already at reference-class throughput; no further
  optimization was applied in this round because the remaining
  variance is input-dependent (markup density), not allocator-bound.
- Typing-latency end-to-end measures live in
  `docs/storico/bench/typing-latency.md` (2.4 ms p50 key→draw on an
  Intel i7-1355U under Xvfb; re-measured 2026-12-11 on an Intel N97
  under software rendering, where tiny-skia rasterization dominates
  and application-side update+view is ~6 ms p50).
