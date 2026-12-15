#!/usr/bin/env bash
# Cattura screenshot per docs/manuali/ su Xvfb isolato (niente display reale).
# Uso: tools/capture_manual.sh [cartella-output]
# Default output: docs/manuali/img (i nomi sono quelli referenziati dal manuale).
# Richiede Xvfb, xdotool, ImageMagick (import). Binario: $OXIPAD_BIN,
# poi target/fast/oxipad, poi ~/.local/bin/oxipad.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
DISPLAY_NAME=${OXIPAD_DISPLAY:-:105}
export DISPLAY=$DISPLAY_NAME
OUT=${1:-$ROOT/docs/manuali/img}
HOME_DIR=${OXIPAD_HOME:-/tmp/opencode/manual-home}
BIN=${OXIPAD_BIN:-}
[ -n "$BIN" ] || { [ -x "$ROOT/target/fast/oxipad" ] && BIN="$ROOT/target/fast/oxipad" || BIN="$HOME/.local/bin/oxipad"; }
DISPLAY_NUM=${DISPLAY_NAME#:}
DISPLAY_NUM=${DISPLAY_NUM%%.*}

for tool in Xvfb xdotool import; do
    command -v "$tool" >/dev/null || { echo "manca $tool" >&2; exit 2; }
done
[ -x "$BIN" ] || { echo "binario assente: $BIN" >&2; exit 2; }

mkdir -p "$OUT" "$HOME_DIR/config"
# Interfaccia inglese nelle catture (il manuale EN mostra la UI EN).
printf 'schema = 1\n\n[i18n]\nlanguage = "en"\n' >"$HOME_DIR/config/settings.toml"
DOC="$HOME_DIR/esempio.tex"
cat >"$DOC" <<'EOF'
\documentclass{article}
\usepackage[utf8]{inputenc}
\begin{document}

\section{Introduction}
\label{sec:intro}

This is a sample document for the manual.
Section \ref{sec:intro} shows cross-references.

\begin{equation}
  E = mc^2
\end{equation}

\begin{table}[h]
  \begin{tabular}{lcr}
    Name & City & Age \\
    Anna & Roma & 30 \\
    Bob & Milano & 25 \\
  \end{tabular}
\end{table}

\end{document}
EOF

XVFB_PID=
APP_PID=
cleanup() {
    [ -n "$APP_PID" ] && kill "$APP_PID" 2>/dev/null || true
    [ -n "$XVFB_PID" ] && kill "$XVFB_PID" 2>/dev/null || true
}
trap cleanup EXIT

if [ ! -S "/tmp/.X11-unix/X$DISPLAY_NUM" ]; then
    Xvfb "$DISPLAY_NAME" -screen 0 1600x950x24 -nolisten tcp >"$HOME_DIR/xvfb.log" 2>&1 &
    XVFB_PID=$!
    sleep 1
fi

"$BIN" "$DOC" >"$HOME_DIR/app.log" 2>&1 &
APP_PID=$!
WINDOW=
for _ in $(seq 1 60); do
    WINDOW=$(xdotool search --name "OxiPad" 2>/dev/null | head -1 || true)
    [ -n "$WINDOW" ] && break
    sleep 0.2
done
[ -n "$WINDOW" ] || { echo "finestra non trovata (log: $HOME_DIR/app.log)" >&2; exit 1; }
xdotool windowfocus "$WINDOW" || true
xdotool windowsize "$WINDOW" 1600 950 2>/dev/null || true
sleep 2.5
# Click preliminare: con Xvfb il focus iniziale può mancare e i tasti
# seguenti andrebbero persi (verificato: shot Cerca identico alla main).
xdotool mousemove 400 300 click 1 2>/dev/null || true
sleep 0.5

shot() {
    import -window "$WINDOW" "$OUT/$1.png"
}

shot main-window

# Anteprima PDF (F12 nel harness smoke): compila il documento così
# la preview mostra la pagina renderizzata, non solo la struttura.
( cd "$HOME_DIR" && pdflatex -interaction=nonstopmode esempio.tex >/dev/null 2>&1 ) || true
xdotool key F12
sleep 1.2
shot pdf-preview
xdotool key F12
sleep 0.3

# Pannello Cerca/Sostituisci agganciato, con query attiva.
xdotool key ctrl+shift+f
sleep 0.6
xdotool type --delay 60 "Section"
sleep 0.8
shot find-panel
# Focus nell'editor, poi Esc chiude il pannello Cerca (da input non chiude).
xdotool mousemove 400 300 click 1 2>/dev/null || true
sleep 0.3
xdotool key Escape
sleep 0.3

# Modalità flottante del Cerca: riapre il pannello e spunta "Floating".
xdotool key ctrl+shift+f
sleep 0.6
xdotool mousemove 18 910 click 1 2>/dev/null || true
sleep 0.8
shot find-floating

if grep -qiE 'panic|thread .* panicked' "$HOME_DIR/app.log"; then
    echo "panic nel log: $HOME_DIR/app.log" >&2
    exit 1
fi

echo "OK: screenshot in $OUT"
ls -lh "$OUT"
