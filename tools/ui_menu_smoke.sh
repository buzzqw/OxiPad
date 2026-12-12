#!/usr/bin/env bash
# Verifica riproducibile della menubar su un display Xvfb isolato.
#
# Non tocca ~/.config/oxipad: usa OXIPAD_HOME in una cartella temporanea e
# salva gli screenshot in $OUT (predefinita /tmp/oxipad-ui-smoke).
#
# Uso:
#   cargo build --profile fast -p oxi-desktop
#   tools/ui_menu_smoke.sh
#   OXIPAD_DISPLAY=:105 OUT=/tmp/mie-shot tools/ui_menu_smoke.sh
#
# Richiede Xvfb, xdotool e ImageMagick (import).
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
DISPLAY_NAME=${OXIPAD_DISPLAY:-:104}
export DISPLAY=$DISPLAY_NAME
OUT=${OUT:-/tmp/oxipad-ui-smoke}
HOME_DIR=${OXIPAD_HOME:-/tmp/oxipad-ui-home}
BIN=${OXIPAD_BIN:-$ROOT/target/fast/oxipad}
DOC=${OXIPAD_DOC:-$HOME_DIR/nota.md}
DISPLAY_NUM=${DISPLAY_NAME#:}
DISPLAY_NUM=${DISPLAY_NUM%%.*}

for tool in Xvfb xdotool import; do
    command -v "$tool" >/dev/null || {
        echo "manca $tool" >&2
        exit 2
    }
done
[ -x "$BIN" ] || {
    echo "binario assente: $BIN" >&2
    echo "compila prima con: cargo build --profile fast -p oxi-desktop" >&2
    exit 2
}

mkdir -p "$OUT" "$HOME_DIR"
cat >"$DOC" <<'EOF'
# Nota di prova

Testo con **grassetto**, *corsivo* e `codice`.

## Sezione

- primo punto
- secondo punto con [link](https://example.com)

```rust
fn main() { println!("ciao"); }
```
EOF

XVFB_PID=
APP_PID=
cleanup() {
    [ -n "$APP_PID" ] && kill "$APP_PID" 2>/dev/null || true
    [ -n "$XVFB_PID" ] && kill "$XVFB_PID" 2>/dev/null || true
}
trap cleanup EXIT

if [ ! -S "/tmp/.X11-unix/X$DISPLAY_NUM" ]; then
    Xvfb "$DISPLAY_NAME" -screen 0 1280x800x24 -nolisten tcp \
        >"$OUT/xvfb.log" 2>&1 &
    XVFB_PID=$!
    sleep 1
fi

"$BIN" "$DOC" >"$OUT/app.log" 2>&1 &
APP_PID=$!
WINDOW=
for _ in $(seq 1 60); do
    WINDOW=$(xdotool search --name "OxiPad" 2>/dev/null | head -1 || true)
    [ -n "$WINDOW" ] && break
    sleep 0.2
done
if [ -z "$WINDOW" ]; then
    echo "finestra OxiPad non trovata (log: $OUT/app.log)" >&2
    exit 1
fi
xdotool windowfocus "$WINDOW"

shot() {
    xdotool mousemove 1100 700 2>/dev/null || true
    sleep 0.4
    import -window root "$OUT/$1.png"
}

shot 00-avvio

# Un fotogramma per ogni menu principale: F10 apre File, → passa al
# successivo (con un documento Markdown compare anche il menu Markdown).
xdotool key F10
sleep 0.4
for index in $(seq 0 12); do
    if [ "$index" -gt 0 ]; then
        xdotool key --clearmodifiers Right
        sleep 0.35
    fi
    shot "10-menu-$index"
done
xdotool key Escape
sleep 0.3

# Palette comandi e filtro.
xdotool key ctrl+shift+p
sleep 0.5
shot 20-palette
xdotool type --delay 70 "tema"
sleep 0.5
shot 21-palette-filtro
xdotool key Escape
sleep 0.3
xdotool key Escape
sleep 0.3

# Focus mode e anteprima a destra.
xdotool key F11
sleep 0.6
shot 30-focus
xdotool key F11
sleep 0.4
xdotool key F12
sleep 0.8
shot 31-anteprima
xdotool key F12
sleep 0.3

if grep -qiE 'panic|thread .* panicked' "$OUT/app.log"; then
    echo "panic nel log: $OUT/app.log" >&2
    exit 1
fi

echo "OK: screenshot in $OUT"
echo "    log: $OUT/app.log (vuoto = nessun panic)"
