# pq-desktop (U3 spike)

Finestra minima con **iced 0.14**, renderer software `tiny-skia`, backend X11.
Serve a misurare toolchain, tempi di build e dimensione del binario.

```bash
cargo build --release -p pq-desktop
cargo run --release -p pq-desktop
```

Dipendenze Linux: nessuna libreria di sviluppo X11/Wayland (x11rb e
xkbcommon-dl caricano le librerie a runtime). Con GPU e Wayland si aggiungono
le feature `wgpu` e `wayland` quando il cancello D-04 le richiede.
