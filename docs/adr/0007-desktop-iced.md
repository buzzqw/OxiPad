# 0007 — Desktop con iced (ripiego da gpui-kit/GPUI)

- **Stato**: accettato
- **Data**: 2026-12-09
- **Decisori**: maintainer
- **Requisiti toccati**: `T1`, `T2`, `T3`, `P1`, `P2`, `P8`, `A1`–`A4`
- **Supera**: `ADR-0006` (gpui-kit/GPUI)
- **Chiude**: `D-04` (toolkit UI desktop)

## Contesto

ADR-0006 aveva scelto `gpui-kit 0.13.0` su `gpui-pre 0.3.16`. In fase di
spike è emerso che:

1. `gpui-pre 0.3.16` usa `std::mem::DropGuard`, API **instabile** della
   standard library (rust-lang/rust#144426): richiede nightly o
   `RUSTC_BOOTSTRAP=1`.
2. Tutte le versioni rilasciate di `gpui-kit` (0.6–0.13) dipendono da
   `gpui-pre`, quindi ereditano il problema. `gpui-pre` è per definizione uno
   snapshot pre-rilascio.
3. La release stabile `gpui 0.2.2` non compila su Rust stabile per una
   dipendenza vecchia (`xattr`/`libc`, `ENOATTR`).
4. Il benchmark `docs/bench/ui-frameworks.md` su 100k–4GB righe dà iced
   sotto i 16 ms/frame anche con Vulkan software, contro ~49 ms/frame di GPUI,
   con metà RAM e un binario 6,9 MB contro 36 MB.

Il maintainer ha chiesto esplicitamente sistemi **rilasciati**, non
pre-release, e di evitare il rischio di rifacimento legato a GPUI.

## Opzioni

| Opzione | Esito |
|---|---|
| A. gpui-kit 0.13 + gpui-pre | rifiutata: nightly, pre-release, API instabile |
| B. gpui-kit più vecchia | rifiutata: dipende comunque da gpui-pre |
| C. gpui 0.2.2 stabile | rifiutata: non compila su Rust stabile |
| D. iced 0.14 | **scelta** |

## Decisione

Il frontend desktop usa **iced 0.14.0**, pinnato. Lo spike parte con renderer
software `tiny-skia` e backend X11; `wgpu` e Wayland si aggiungono quando il
cancello D-04 li richiede. `oxi-ui-model` resta indipendente dal toolkit.

## Conseguenze

- Niente `gpui-kit`: menu, tab, palette, statusbar e pannelli sono widget
  iced/custom. Era già previsto per l'editor.
- L'editor ad alte prestazioni resta un widget custom; il benchmark misura il
  costo del toolkit, non sostituisce P2/P3/P4 sull'editor completo.
- Accessibilità, IME e menu nativi vanno verificati presto (unità U3/U7).
- Il modello `oxi-ui-model` non cambia: il confine comandi→snapshot→eventi è
  già indipendente dal toolkit.

## Verifica

- `cargo build --release -p oxi-desktop` su Rust stabile.
- Finestra 800×500 aperta sotto Xvfb.
- Benchmark riproducibile: `tools/bench/frameworks/`.

## Come si annulla

Il frontend è sottile e `oxi-ui-model` non dipende da iced. Un cambio di
toolkit sostituisce `crates/oxi-desktop`, non il modello né i kernel.
