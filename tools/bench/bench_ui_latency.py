#!/usr/bin/env python3
"""Misura la latenza di digitazione di OxiPad end-to-end.

Avvia `oxipad` in un display Xvfb isolato, apre un documento LaTeX da 1 MB,
inietta N tasti con `xdotool` e legge i campioni scritti dalla strumentazione
`OXIPAD_UI_BENCH=1` (una riga CSV per tasto: update, view, draw, minimap,
menubar, refresh dell'outline/anteprima).

La misura `latency_ms` va dall'arrivo del tasto a `update` fino al messaggio
che iced emette dopo il `present` del frame che lo ha disegnato: è la latenza
percepita lato applicazione, esclusa solo la coda X11 fra `xdotool` e winit.

Uso:
    python3 tools/bench/bench_ui_latency.py --binary target/fast/oxipad
    python3 tools/bench/bench_ui_latency.py --scenario outline --keys 300

Scenari: `base` (pannello File), `outline` (pannello Outline aperto),
`preview` (pannello anteprima a destra), `minimap` (minimappa attiva),
`all` (esegue tutti e quattro in sequenza e stampa il confronto).

`--display :0` usa un display X reale (GPU vera) invece di Xvfb: la finestra
compare sul desktop per la durata della misura.

Dipendenze: Xvfb, xdotool. Nessuna rete e nessun dato utente: `OXIPAD_HOME`
punta a una cartella temporanea.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = pathlib.Path(__file__).resolve().parents[2]
TARGET_BYTES = 1024 * 1024
UNIT = (
    "\\section{Sezione}\n"
    "Testo con $x^2$ e \\textbf{grassetto}.\n"
    "\\begin{equation}\n"
    "  a = b + c\n"
    "\\end{equation}\n"
)
SCENARIOS = ("base", "outline", "preview", "minimap")


def proc_stats(pid: int) -> tuple[int, float]:
    """RSS in KB e tempo CPU (utente+sistema) in secondi da /proc."""
    rss = 0
    for line in pathlib.Path(f"/proc/{pid}/status").read_text().splitlines():
        if line.startswith("VmRSS:"):
            rss = int(line.split()[1])
    fields = pathlib.Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    ticks = os.sysconf("SC_CLK_TCK")
    return rss, (int(fields[11]) + int(fields[12])) / ticks


def make_document(directory: pathlib.Path, source: str | None = None) -> pathlib.Path:
    if source:
        # Documento reale: copiato nella cartella temporanea (mai modificato).
        original = pathlib.Path(source)
        path = directory / original.name
        shutil.copyfile(original, path)
        return path
    path = directory / "bench.tex"
    text = UNIT * (TARGET_BYTES // len(UNIT) + 2)
    path.write_text(text[:TARGET_BYTES], encoding="utf-8")
    return path


def make_home(directory: pathlib.Path, scenario: str) -> pathlib.Path:
    home = directory / "home"
    (home / "config").mkdir(parents=True, exist_ok=True)
    (home / "data").mkdir(parents=True, exist_ok=True)
    settings = ["schema = 1", "", "[editor]"]
    if scenario == "minimap":
        settings.append("show_minimap = true")
    else:
        settings.append("show_minimap = false")
    (home / "config" / "settings.toml").write_text("\n".join(settings) + "\n")
    panels = {
        "left_open": True,
        "left_tab": 1 if scenario == "outline" else 0,
        "bottom_open": False,
        "bottom_tab": 0,
        "left_width": 240,
        "bottom_height": 180,
        "right_open": scenario == "preview",
        "right_width": 420,
    }
    session = {
        "schema": 1,
        "active": 0,
        "tabs": [],
        "panels": panels,
        "unsaved": [],
    }
    (home / "data" / "session.json").write_text(json.dumps(session))
    return home


def free_display(start: int = 90) -> str:
    for number in range(start, start + 40):
        if not pathlib.Path(f"/tmp/.X11-unix/X{number}").exists():
            return f":{number}"
    raise RuntimeError("nessun display X libero")


def start_xvfb(display: str) -> subprocess.Popen:
    process = subprocess.Popen(
        ["Xvfb", display, "-screen", "0", "1400x900x24", "-nolisten", "tcp"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    socket = pathlib.Path(f"/tmp/.X11-unix/X{display[1:]}")
    for _ in range(100):
        if socket.exists():
            time.sleep(0.2)
            return process
        if process.poll() is not None:
            raise RuntimeError("Xvfb è terminato subito")
        time.sleep(0.05)
    raise RuntimeError("Xvfb non ha creato il socket")


def run_xdotool(display: str, *args: str) -> str:
    env = dict(os.environ, DISPLAY=display)
    result = subprocess.run(
        ["xdotool", *args],
        env=env,
        capture_output=True,
        text=True,
        check=False,
    )
    if result.returncode != 0:
        raise RuntimeError(
            f"xdotool {' '.join(args)}: {result.stderr.strip() or result.stdout.strip()}"
        )
    return result.stdout


def wait_window(display: str, timeout: float = 60.0) -> str:
    deadline = time.monotonic() + timeout
    env = dict(os.environ, DISPLAY=display)
    last = ""
    while time.monotonic() < deadline:
        result = subprocess.run(
            ["xdotool", "search", "--onlyvisible", "--name", "OxiPad"],
            env=env,
            capture_output=True,
            text=True,
            check=False,
        )
        last = result.stdout.strip()
        if result.returncode == 0 and last:
            return last.splitlines()[-1]
        time.sleep(0.2)
    raise RuntimeError(f"finestra OxiPad non trovata ({last!r})")


def window_geometry(display: str, window: str) -> dict[str, int]:
    out = run_xdotool(display, "getwindowgeometry", "--shell", window)
    values = {}
    for line in out.splitlines():
        if "=" in line:
            key, value = line.split("=", 1)
            values[key] = int(value)
    return values


def row_count(path: pathlib.Path) -> int:
    if not path.is_file():
        return 0
    try:
        with path.open("rb") as handle:
            return max(0, sum(1 for _ in handle) - 1)
    except OSError:
        return 0


def inject_keys(
    display: str,
    window: str,
    keys: int,
    interval_ms: int,
    warmup: int,
    csv_path: pathlib.Path,
    wait_ms: int,
    cursor: str,
    jitter: bool,
    on_ready=lambda: None,
) -> int:
    # Un clic dentro l'editor porta il cursore lì e dà il fuoco al canvas.
    geometry = window_geometry(display, window)
    x = geometry.get("X", 0) + min(420, max(260, geometry.get("WIDTH", 1200) // 3))
    y = geometry.get("Y", 0) + min(220, max(120, geometry.get("HEIGHT", 800) // 4))
    run_xdotool(display, "mousemove", "--sync", str(x), str(y))
    run_xdotool(display, "click", "1")
    time.sleep(0.3)
    if cursor == "end":
        # Come il benchmark P2: cursore in fondo al documento da 1 MB.
        run_xdotool(display, "key", "--clearmodifiers", "ctrl+End")
        time.sleep(0.5)
    elif cursor == "middle":
        # Metà documento: Ctrl+G (vai alla riga) non serve, bastano PagGiù.
        run_xdotool(display, "key", "--clearmodifiers", "ctrl+End")
        time.sleep(0.3)
        for _ in range(4):
            run_xdotool(display, "key", "--clearmodifiers", "--repeat", "200", "Page_Up")
        time.sleep(0.5)
    interval = max(0, interval_ms) / 1000.0
    misses = 0
    # Da qui si contano solo i tasti, non il posizionamento del cursore
    # (`middle` da solo fa 800 PagSu).
    on_ready()
    for index in range(warmup + keys):
        before = row_count(csv_path)
        if jitter:
            # Due eventi mouse prima del tasto: misura il costo del listener
            # grezzo su `CursorMoved` che l'app riceve sempre.
            run_xdotool(display, "mousemove_relative", "--", "1", "0")
            run_xdotool(display, "mousemove_relative", "--", "-1", "0")
        run_xdotool(display, "key", "--clearmodifiers", "a")
        if wait_ms > 0:
            deadline = time.monotonic() + wait_ms / 1000.0
            while time.monotonic() < deadline:
                if row_count(csv_path) > before:
                    break
                time.sleep(0.01)
            else:
                misses += 1
        if interval:
            time.sleep(interval)
    return misses


def percentile(values: list[float], fraction: float) -> float:
    if not values:
        return 0.0
    ordered = sorted(values)
    rank = max(0, min(len(ordered) - 1, math.ceil(fraction * len(ordered)) - 1))
    return ordered[rank]


def summarize(rows: list[dict[str, float]]) -> dict[str, dict[str, float]]:
    fields = (
        "latency_ms",
        "update_ms",
        "view_ms",
        "draw_ms",
        "minimap_ms",
        "menus_ms",
    )
    summary = {}
    for field in fields:
        values = [row.get(field, 0.0) for row in rows]
        summary[field] = {
            "p50": percentile(values, 0.50),
            "p95": percentile(values, 0.95),
            "p99": percentile(values, 0.99),
            "max": max(values, default=0.0),
            "mean": sum(values) / len(values) if values else 0.0,
        }
    return summary


def read_rows(path: pathlib.Path) -> list[dict[str, float]]:
    if not path.is_file():
        return []
    lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
    if not lines:
        return []
    header = lines[0].split(",")
    rows = []
    for line in lines[1:]:
        values = line.split(",")
        if len(values) != len(header):
            continue
        try:
            rows.append({name: float(value) for name, value in zip(header, values)})
        except ValueError:
            continue
    return rows


def run_scenario(
    binary: pathlib.Path,
    scenario: str,
    keys: int,
    interval_ms: int,
    warmup: int,
    wait_ms: int,
    cursor: str,
    jitter: bool,
    keep_temp: bool,
    document_source: str | None = None,
    real_display: str | None = None,
) -> dict:
    work = pathlib.Path(tempfile.mkdtemp(prefix=f"oxipad-bench-{scenario}-", dir="/tmp"))
    # `--display :0`: display reale (GPU vera, wgpu); altrimenti Xvfb
    # isolato (rendering software).
    display = real_display or free_display()
    xvfb = None if real_display else start_xvfb(display)
    app = None
    log_path = work / "app.log"
    csv_path = work / "typing.csv"
    try:
        document = make_document(work, document_source)
        home = make_home(work, scenario)
        env = dict(
            os.environ,
            DISPLAY=display,
            OXIPAD_HOME=str(home),
            OXIPAD_UI_BENCH="1",
            OXIPAD_UI_BENCH_OUT=str(csv_path),
        )
        with log_path.open("wb") as log:
            app = subprocess.Popen(
                [str(binary), str(document)],
                env=env,
                stdout=log,
                stderr=subprocess.STDOUT,
            )
        window = wait_window(display)
        run_xdotool(display, "windowmap", window)
        for _ in range(50):
            try:
                run_xdotool(display, "windowfocus", window)
                break
            except RuntimeError:
                time.sleep(0.1)
        else:
            raise RuntimeError("impossibile dare il fuoco alla finestra OxiPad")
        # Lascia finire apertura del MB, primo outline e primo frame.
        time.sleep(2.0)
        rss_open, _ = proc_stats(app.pid)
        # CPU a riposo su 5 s, prima di scrivere.
        _, cpu_before = proc_stats(app.pid)
        time.sleep(5.0)
        _, cpu_after = proc_stats(app.pid)
        idle_cpu = (cpu_after - cpu_before) / 5.0 * 100.0
        started = []
        misses = inject_keys(
            display, window, keys, interval_ms, warmup, csv_path, wait_ms, cursor, jitter,
            on_ready=lambda: started.extend((time.monotonic(), proc_stats(app.pid)[1])),
        )
        typing_start, cpu_typing_before = started
        # Attende l'ultimo frame strumentato.
        time.sleep(0.3)
        rss_typed, cpu_typing_after = proc_stats(app.pid)
        typing_cpu = (cpu_typing_after - cpu_typing_before) / (time.monotonic() - typing_start) * 100.0
        if app.poll() is not None:
            raise RuntimeError(f"oxipad è uscito con codice {app.returncode}")
        rows = read_rows(csv_path)
        if not rows:
            detail = log_path.read_text(encoding="utf-8", errors="replace")[-2000:]
            raise RuntimeError(f"nessun campione dal benchmark:\n{detail}")
        measured = rows[-keys:]
        summary = summarize(measured)
        counters = {name: int(measured[-1].get(name, 0)) for name in (
            "mouse_events_total",
            "menus_calls_total",
            "menus_builds_total",
            "outline_refreshes_total",
            "preview_refreshes_total",
        )}
        result = {
            "scenario": scenario,
            "keys_injected": warmup + keys,
            "keys_measured": len(measured),
            "interval_ms": interval_ms,
            "summary": summary,
            "counters": counters,
            "coalesced": int(measured[-1].get("coalesced", 0)),
            "sync_misses": misses,
            "document": document.name,
            "document_bytes": document.stat().st_size,
            "rss_open_mb": rss_open / 1024,
            "rss_typed_mb": rss_typed / 1024,
            "idle_cpu_pct": idle_cpu,
            "typing_cpu_pct": typing_cpu,
            "cpu_ms_per_key": (cpu_typing_after - cpu_typing_before) * 1000.0 / (warmup + keys),
            "log": str(log_path),
        }
        return result
    finally:
        if app is not None and app.poll() is None:
            app.terminate()
            try:
                app.wait(timeout=5)
            except subprocess.TimeoutExpired:
                app.kill()
        if xvfb is not None and xvfb.poll() is None:
            xvfb.terminate()
            try:
                xvfb.wait(timeout=5)
            except subprocess.TimeoutExpired:
                xvfb.kill()
        if keep_temp:
            print(f"[temp] {work}", file=sys.stderr)
        else:
            shutil.rmtree(work, ignore_errors=True)


def format_ms(value: float) -> str:
    return f"{value:7.2f}"


def print_result(result: dict) -> None:
    print(
        f"\nscenario {result['scenario']}: {result['keys_measured']} campioni su "
        f"{result['keys_injected']} tasti, intervallo {result['interval_ms']} ms"
    )
    if result["coalesced"]:
        print(f"  attenzione: {result['coalesced']} tasti accorpati in un frame")
    if result["sync_misses"]:
        print(f"  attenzione: {result['sync_misses']} tasti senza campione entro il timeout")
    print("  fase        p50     p95     p99     max    media")
    labels = {
        "latency_ms": "tasto→draw",
        "update_ms": "update",
        "view_ms": "view",
        "draw_ms": "draw editor",
        "minimap_ms": "draw minimappa",
        "menus_ms": "menubar",
    }
    for field, label in labels.items():
        stats = result["summary"][field]
        print(
            f"  {label:<12}"
            f"{format_ms(stats['p50'])} {format_ms(stats['p95'])} "
            f"{format_ms(stats['p99'])} {format_ms(stats['max'])} "
            f"{format_ms(stats['mean'])}"
        )
    print(
        f"  documento {result['document']} ({result['document_bytes'] // 1024} KB): "
        f"RSS {result['rss_open_mb']:.0f} MB aperto, {result['rss_typed_mb']:.0f} MB dopo la digitazione; "
        f"CPU a riposo {result['idle_cpu_pct']:.2f}%, durante la digitazione {result['typing_cpu_pct']:.1f}%, "
        f"{result['cpu_ms_per_key']:.1f} ms per tasto"
    )
    counters = result["counters"]
    print(
        "  lavoro: menubar {menus_builds_total}/{menus_calls_total} costruzioni, "
        "outline {outline_refreshes_total}, anteprima {preview_refreshes_total}, "
        "eventi mouse {mouse_events_total}".format(**counters)
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", default=str(ROOT / "target/fast/oxipad"))
    parser.add_argument("--scenario", default="base", choices=(*SCENARIOS, "all"))
    parser.add_argument("--keys", type=int, default=200, help="tasti misurati")
    parser.add_argument("--warmup", type=int, default=20, help="tasti scartati")
    parser.add_argument("--interval-ms", type=int, default=20, help="pausa minima fra tasti")
    parser.add_argument(
        "--wait-ms",
        type=int,
        default=5000,
        help="attesa massima del campione di un tasto (0 = non sincronizzare)",
    )
    parser.add_argument(
        "--cursor",
        choices=("end", "click", "middle"),
        default="end",
        help="posizione iniziale del cursore (default: fondo del documento)",
    )
    parser.add_argument("--keep-temp", action="store_true")
    parser.add_argument(
        "--document",
        help="documento reale da aprire (copiato in una cartella temporanea)",
    )
    parser.add_argument(
        "--mouse-jitter",
        action="store_true",
        help="muove il mouse di 1 px prima di ogni tasto (costo del listener grezzo)",
    )
    parser.add_argument(
        "--display",
        help="display X esistente (es. :0) al posto di Xvfb: misura con la GPU reale",
    )
    parser.add_argument("--json-out", help="scrive i risultati in JSON")
    args = parser.parse_args()

    binary = pathlib.Path(args.binary).resolve()
    if not binary.is_file():
        print(f"binario non trovato: {binary}", file=sys.stderr)
        return 2
    for tool in ("xdotool",) if args.display else ("Xvfb", "xdotool"):
        if shutil.which(tool) is None:
            print(f"strumento richiesto assente: {tool}", file=sys.stderr)
            return 2

    scenarios = SCENARIOS if args.scenario == "all" else (args.scenario,)
    results = []
    for scenario in scenarios:
        result = run_scenario(
            binary,
            scenario,
            args.keys,
            args.interval_ms,
            args.warmup,
            args.wait_ms,
            args.cursor,
            args.mouse_jitter,
            args.keep_temp,
            args.document,
            args.display,
        )
        results.append(result)
        print_result(result)

    if len(results) > 1:
        print("\nconfronto (p95 tasto→frame):")
        for result in results:
            stats = result["summary"]["latency_ms"]
            print(
                f"  {result['scenario']:<8} p50 {stats['p50']:.2f} ms  "
                f"p95 {stats['p95']:.2f} ms  p99 {stats['p99']:.2f} ms"
            )

    if args.json_out:
        pathlib.Path(args.json_out).write_text(
            json.dumps(results, indent=2, ensure_ascii=False) + "\n",
            encoding="utf-8",
        )
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except RuntimeError as error:
        print(f"errore: {error}", file=sys.stderr)
        raise SystemExit(1)
