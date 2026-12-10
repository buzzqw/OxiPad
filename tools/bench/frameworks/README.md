# Benchmark UI: iced vs GPUI

Due app **equivalenti**: mmap dello stesso file, 50 righe visibili, 200 salti,
stessa finestra 1200×800. Non sono un editor: misurano il costo di
costruzione+layout+frame del toolkit, non la logica di editing.

```bash
python tools/bench/frameworks/gen_data.py /home/andres/oxi-bench-data

# iced (Rust stabile)
cd tools/bench/frameworks/iced
cargo build --release
DISPLAY=:99 PQ_BENCH_FILE=/home/andres/oxi-bench-data/bench-100k.txt \
  ./target/release/oxi-bench-iced

# GPUI (richiede nightly: usa std::mem::DropGuard)
cd tools/bench/frameworks/gpui
cargo +nightly build --release
DISPLAY=:99 PQ_BENCH_FILE=/home/andres/oxi-bench-data/bench-100k.txt \
  ./target/release/oxi-bench-gpui
```

Su Linux servono `xvfb`, `libfontconfig1-dev`, `libxkbcommon-dev`,
`libxkbcommon-x11-dev`, `libxcb1-dev`, `libxcb-xkb-dev` e un ICD Vulkan.
I risultati completi sono in [`docs/bench/ui-frameworks.md`](../../../docs/bench/ui-frameworks.md).
