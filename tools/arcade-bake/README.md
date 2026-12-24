# arcade-bake

Renders the sprites of the hidden games (`crates/oxi-arcade`) with a small
offline path tracer. It is a workspace of its own: OxiPad never builds it and
only ships the resulting images.

Sources: four free [KayKit](https://kaylousberg.com) packs by Kay Lousberg,
all CC0 1.0 (not stored here), plus models written as distance fields in
`src/models.rs`. `PACKS` must contain these folders:

```text
KayKit_Medieval_Hexagon_Pack_1.0_FREE  KayKit_Forest_Nature_Pack_1.0_FREE
KayKit_Skeletons_1.1_FREE              KayKit_Adventurers_2.0_FREE
```

```bash
cargo build --release
BAKE_THREADS=1 nice -n 19 target/release/arcade-bake bake PACKS OUT [SHEET...]
python3 pack.py OUT [OUT2...] ../../crates/oxi-arcade/assets
```

`bake` writes one PNG atlas per sheet and `index.txt`
(`@name pixels-per-unit anchor-x anchor-y`, then `x y w h trim-x trim-y` per
frame). A sheet argument is a name prefix: only those are rendered. Everything
takes about an hour of one core.

`pack.py` (needs Pillow) removes sampling noise from the shadows, trims the
frames and writes lossy WebP. When a sheet is in several folders the last wins.
