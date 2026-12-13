# 0016 — Motore del terminale: alacritty_terminal; SVN fuori ambito

- **Stato**: accettato
- **Data**: 2026-12-13

## Contesto

NotePadPQ 2.3.1 ha un «terminale unificato»: nel pannello Build il
pulsante «Terminale» sostituisce il log con una shell vera (xterm.js in
una WebEngineView, con PTY). OxiPad aveva già una PTY (`portable-pty`), ma
mostrava l'output ripulito dalle sequenze ANSI: niente colori, cursore,
schermo alternativo, quindi niente `vim`, `less`, `htop`.

Serviva un motore di emulazione VT in Rust. Opzioni valutate:

| Motore | Linguaggio | Note |
|---|---|---|
| `alacritty_terminal` 0.26 | Rust | Apache-2.0, maturo, lo usa Zed; parser `vte` (il crate Rust di Alacritty, **non** la libreria VTE di GNOME), nessuna dipendenza C |
| libghostty-vt (Ghostty) | Zig | da Rust solo con binding FFI non ufficiali 0.x (`mnml-libghostty-vt`, `ghostty-vt-sys`) che collegano un binario precompilato: build Windows/macOS più fragili |
| motore di WezTerm | Rust | parser proprio (`vtparse`), ma su crates.io solo come fork di terzi (`tattoy-wezterm-term` 0.1.0-fork) |

L'utente ha chiesto se fosse possibile usare Ghostty o qualcosa in Rust al
posto di `vte`; spiegata la differenza, ha scelto `alacritty_terminal`.

Sempre il 2026-12-13 l'utente ha detto che il pannello SVN di NotePadPQ
2.3.1 (`svn_plugin.py`) non gli interessa.

## Decisione

1. L'emulazione del terminale usa `alacritty_terminal` (modulo
   `crates/oxi-desktop/src/terminal_emu.rs`): griglia, colori 16/256/RGB,
   attributi, cursore, schermo alternativo, 10 000 righe di cronologia,
   risposte del terminale (`PtyWrite`) rimandate alla PTY. Il disegno è di
   OxiPad (righe di `rich_text` a celle fisse); l'area è misurata con
   `sensor` e righe/colonne seguono il pannello.
2. Il terminale vive nel pannello Build come upstream (pulsante
   «Terminale», `Ctrl+Shift+\``), non in una scheda separata.
3. SVN è **fuori ambito**: non si porta e non conta come mancanza di parità.

## Conseguenze

- Il motore è isolato in un modulo: se in futuro esistessero binding
  Rust ufficiali e stabili di libghostty-vt si può sostituire senza
  toccare il pannello.
- Le righe SVN del piano di parità passano a «fuori ambito».
