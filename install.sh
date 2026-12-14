#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PREFIX="${PREFIX:-$HOME/.local}"
BIN_DIR="$PREFIX/bin"
APPS_DIR="$PREFIX/share/applications"
ICON_DIR="$PREFIX/share/icons/hicolor/256x256/apps"
METAINFO_DIR="$PREFIX/share/metainfo"

# PROFILE=fast (predefinito): ottimizzata, ricompila in pochi secondi.
# PROFILE=release: LTO completa, ~3x più veloce per tasto ma ~5 minuti per
# ricompilare; per le build da distribuire.
PROFILE="${PROFILE:-fast}"

cd "$ROOT"
cargo build --profile "$PROFILE" -p oxi-desktop

install -Dm755 "$ROOT/target/$PROFILE/oxipad" "$BIN_DIR/oxipad"
# L'ultima build locale resta anche nel repository (ignorata da git), pronta
# da copiare o lanciare senza cercarla in target/.
install -Dm755 "$ROOT/target/$PROFILE/oxipad" "$ROOT/oxipad"
install -Dm644 "$ROOT/assets/desktop/oxipad.desktop" "$APPS_DIR/oxipad.desktop"
install -Dm644 "$ROOT/assets/icons/NotePadPQ.png" "$ICON_DIR/oxipad.png"
install -Dm644 "$ROOT/assets/desktop/io.github.buzzqw.NotePadPQ.metainfo.xml" "$METAINFO_DIR/io.github.buzzqw.OxiPad.metainfo.xml"

echo "OxiPad ($PROFILE) installato in $BIN_DIR/oxipad"
echo "Ultima build copiata in $ROOT/oxipad"
