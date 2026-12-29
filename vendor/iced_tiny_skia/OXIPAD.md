# Why this copy exists

`iced_tiny_skia` 0.14.1 from crates.io (MIT, see `LICENSE`), used through
`[patch.crates-io]` in the workspace `Cargo.toml`. It draws the window when no
usable GPU is found. Every change is marked `OxiPad:` in the sources and
leaves the pixels identical:

1. `text.rs`, `GlyphCache::allocate`: blank glyphs are cached. Upstream
   hinted and rasterized every space again on every frame.
2. `engine.rs`, `Engine::adjust_clip_mask`: the window-sized clip mask is
   redrawn only when its bounds change. Upstream redraws it for every run of
   canvas text.
3. `text.rs`, `blit`: opaque glyphs are blended directly instead of through
   the generic shader pipeline.
4. `vector.rs`, `Cache::load`: system fonts are read only for an SVG that
   contains text. Upstream reads every installed font file for the first icon.

Pixel test (not part of the workspace tests):

```bash
nice -n 19 cargo test --manifest-path vendor/iced_tiny_skia/Cargo.toml --target-dir target/vendor --lib --features svg
```

When updating iced: copy the matching version here, reapply the marked
changes, run the test. To drop this copy, delete the directory and the
`[patch.crates-io]` entry.
