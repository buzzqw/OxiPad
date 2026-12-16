# Benchmark UI: iced vs GPUI

Two **equivalent** applications: mmap of the same file, 50 visible lines, 200 jumps,
same 1200×800 window. They are not an editor: they measure the cost of
toolkit construction+layout+frame, not editing logic.

```bash
python tools/bench/frameworks/gen_data.py /home/andres/oxi-bench-data

# iced (stable Rust)
cd tools/bench/frameworks/iced
cargo build --release
DISPLAY=:99 PQ_BENCH_FILE=/home/andres/oxi-bench-data/bench-100k.txt \
  ./target/release/oxi-bench-iced

# GPUI (requires nightly: uses std::mem::DropGuard)
cd tools/bench/frameworks/gpui
cargo +nightly build --release
DISPLAY=:99 PQ_BENCH_FILE=/home/andres/oxi-bench-data/bench-100k.txt \
  ./target/release/oxi-bench-gpui
```

On Linux you need `xvfb`, `libfontconfig1-dev`, `libxkbcommon-dev`,
`libxkbcommon-x11-dev`, `libxcb1-dev`, `libxcb-xkb-dev` and a Vulkan ICD.
Full results are in the outputs of the benchmark scripts in this folder.
