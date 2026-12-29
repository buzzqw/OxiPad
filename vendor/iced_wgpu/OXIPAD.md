# Why this copy exists

`iced_wgpu` 0.14.0 from crates.io (MIT, see `LICENSE`), used through
`[patch.crates-io]` in the workspace `Cargo.toml`. It draws the window with the
GPU. The only change is marked `OxiPad:` in `src/image/vector.rs`: system fonts
are read only for an SVG that contains text. Upstream reads every installed
font file to draw the first icon, on top of the reading done for the editor
text. `vendor/iced_tiny_skia` has the same change.

When updating iced: copy the matching version here and reapply the change.
To drop this copy, delete the directory and the `[patch.crates-io]` entry.
