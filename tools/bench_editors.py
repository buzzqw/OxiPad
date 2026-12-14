#!/usr/bin/env python3
"""Startup/memory/CPU benchmark: OxiPad vs Geany, Gedit, Mousepad, Zed.

Method (identical for every editor):
- private Xvfb display (software rendering for everyone);
- fresh per-editor HOME (one discarded warm-up run, then N measured runs);
- startup = wall time from exec to the first mapped window (xdotool poll);
- open time = exec to a window titled with the test file (3 MB LaTeX);
- RSS = sum of VmRSS over the editor's processes (incl. children) after a
  2 s settle; PSS = sum of Pss from /proc/<pid>/smaps_rollup (shared pages
  counted proportionally, the fairer cross-editor memory figure);
  idle CPU = process CPU time over a 4 s idle window.

Usage:  python3 tools/bench_editors.py [--runs 5] [--editors oxipad,zed]
Output: a Markdown table on stdout.
"""

import argparse
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BIG_FILE = ROOT / "samples" / "OBSSv2.tex"
HZ = os.sysconf("SC_CLK_TCK")

EDITORS = {
    "oxipad": {
        "bin": shutil.which("oxipad") or str(Path.home() / ".local/bin/oxipad"),
        "comms": {"oxipad"},
        "pattern": "OxiPad|OBSSv2",
        "env_extra": {},  # OXIPAD_HOME set per home below
    },
    "geany": {
        "bin": shutil.which("geany"),
        "comms": {"geany"},
        "pattern": "Geany|OBSSv2",
        "env_extra": {},
    },
    "gedit": {
        "bin": shutil.which("gedit"),
        "comms": {"gedit"},
        "pattern": "gedit|OBSSv2|Untitled",
        "env_extra": {},
    },
    "mousepad": {
        "bin": shutil.which("mousepad"),
        "comms": {"mousepad"},
        "pattern": "Mousepad|OBSSv2",
        "env_extra": {},
    },
    "zed": {
        "bin": shutil.which("zeditor") or shutil.which("zed"),
        "comms": {"zed-editor", "zeditor", "zed"},
        "pattern": "Zed|OBSSv2",
        "env_extra": {},
    },
}


def proc_table():
    """pid -> (ppid, comm, utime+stime ticks, rss_kb, pgid)."""
    table = {}
    for entry in Path("/proc").iterdir():
        if not entry.name.isdigit():
            continue
        try:
            stat = (entry / "stat").read_text()
            fields = stat[stat.rindex(")") + 2 :].split()
            ppid = int(fields[1])
            utime = int(fields[11])
            stime = int(fields[12])
            comm = stat[stat.index("(") + 1 : stat.rindex(")")]
            rss_kb = 0
            for line in (entry / "status").read_text().splitlines():
                if line.startswith("VmRSS:"):
                    rss_kb = int(line.split()[1])
                    break
            table[int(entry.name)] = (ppid, comm, utime + stime, rss_kb)
        except (OSError, ValueError, IndexError):
            continue
    return table


def matching_pids(comms, exclude):
    return {
        pid
        for pid, (_, comm, _, _) in proc_table().items()
        if comm in comms and pid not in exclude
    }


def family_pids(roots):
    """roots plus all their descendants, from a fresh /proc snapshot."""
    table = proc_table()
    children = {}
    for pid, (ppid, _, _, _) in table.items():
        children.setdefault(ppid, []).append(pid)
    seen, stack = set(), list(roots)
    while stack:
        pid = stack.pop()
        if pid in seen or pid not in table:
            continue
        seen.add(pid)
        stack.extend(children.get(pid, []))
    return seen, table


def pss_kb(pid):
    try:
        for line in Path(f"/proc/{pid}/smaps_rollup").read_text().splitlines():
            if line.startswith("Pss:"):
                return int(line.split()[1])
    except (OSError, ValueError, IndexError):
        pass
    return 0


def family_sums(roots):
    fam, table = family_pids(roots)
    cpu_ticks = sum(table[p][2] for p in fam)
    rss_kb = sum(table[p][3] for p in fam)
    pss = sum(pss_kb(p) for p in fam)
    return cpu_ticks, rss_kb, fam, pss


def kill_family(roots):
    for _ in range(2):
        if not roots:
            return
        fam, _ = family_pids(roots)
        for pid in sorted(fam, reverse=True):
            try:
                os.kill(pid, 15)
            except ProcessLookupError:
                pass
        time.sleep(0.6)
        roots = {p for p in roots if Path(f"/proc/{p}").exists()}
    fam, _ = family_pids(roots)
    for pid in fam:
        try:
            os.kill(pid, 9)
        except ProcessLookupError:
            pass


def wait_window(display, pattern, t0, timeout=30.0):
    """Seconds from t0 until a matching visible window exists."""
    env = {**os.environ, "DISPLAY": display}
    while True:
        out = subprocess.run(
            ["xdotool", "search", "--onlyvisible", "--name", pattern],
            capture_output=True,
            text=True,
            env=env,
        ).stdout.strip()
        if out:
            return time.monotonic() - t0
        if time.monotonic() - t0 > timeout:
            return None
        time.sleep(0.02)


def run_once(name, cfg, display, home, with_file):
    env = {
        **os.environ,
        "DISPLAY": display,
        "HOME": str(home),
        "DBUS_SESSION_BUS_ADDRESS": "/dev/null",
        "XDG_RUNTIME_DIR": str(home / ".runtime"),
    }
    env.update(cfg["env_extra"])
    if name == "oxipad":
        env["OXIPAD_HOME"] = str(home / ".oxipad-home")
    argv = [cfg["bin"]]
    if with_file:
        argv.append(str(BIG_FILE))
    before = {pid for pid, (_, comm, _, _) in proc_table().items() if comm in cfg["comms"]}
    t0 = time.monotonic()
    proc = subprocess.Popen(
        argv,
        env=env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        start_new_session=True,
    )
    startup = wait_window(display, cfg["pattern"], t0)
    opened = wait_window(display, "OBSSv2", t0) if with_file else None
    roots = matching_pids(cfg["comms"], before) | {proc.pid}
    time.sleep(2.0)
    roots |= matching_pids(cfg["comms"], before)
    cpu0, rss_kb, fam, _ = family_sums(roots)
    time.sleep(4.0)
    roots |= matching_pids(cfg["comms"], before)
    cpu1, rss_kb, fam, pss = family_sums(roots)
    elapsed = time.monotonic() - t0
    idle_pct = ((cpu1 - cpu0) / HZ) / 4.0 * 100.0
    result = {
        "startup": startup,
        "opened": opened,
        "rss_mb": rss_kb / 1024.0,
        "pss_mb": pss / 1024.0,
        "idle_cpu": idle_pct,
        "elapsed": elapsed,
    }
    kill_family(roots | fam)
    try:
        proc.wait(timeout=3)
    except subprocess.TimeoutExpired:
        proc.kill()
    time.sleep(0.5)
    return result


def summarise(values):
    vals = sorted(v for v in values if v is not None)
    if not vals:
        return None
    return statistics.median(vals)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument(
        "--editors", default="oxipad,geany,gedit,mousepad,zed", help="comma list"
    )
    parser.add_argument("--display", default=":97")
    parser.add_argument(
        "--real-display",
        action="store_true",
        help="run on the existing $DISPLAY instead of a private Xvfb "
        "(editors will show real windows; results reflect the GPU path)",
    )
    args = parser.parse_args()
    if args.real_display:
        args.display = os.environ.get("DISPLAY", ":0")

    for tool in ("xdotool", "Xvfb"):
        if not shutil.which(tool):
            sys.exit(f"missing tool: {tool}")

    xvfb = None
    if not args.real_display:
        xvfb = subprocess.Popen(
            ["Xvfb", args.display, "-screen", "0", "1600x1000x24"],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        time.sleep(1.5)
    base = Path(tempfile.mkdtemp(prefix="oxipad-bench-"))
    print(f"bench homes: {base}  display: {args.display}", file=sys.stderr)
    try:
        rows = []
        for name in args.editors.split(","):
            cfg = EDITORS[name]
            if not cfg["bin"] or not Path(cfg["bin"]).exists():
                print(f"skip {name}: binary not found", file=sys.stderr)
                continue
            home = base / name
            (home / ".runtime").mkdir(parents=True)
            try:
                os.chmod(home / ".runtime", 0o700)
            except OSError:
                pass
            run_once(name, cfg, args.display, home, with_file=False)  # warm-up
            empty = [run_once(name, cfg, args.display, home, False) for _ in range(args.runs)]
            big = [run_once(name, cfg, args.display, home, True) for _ in range(args.runs)]
            rows.append((name, empty, big))
            print(f"done {name}", file=sys.stderr)
    finally:
        if xvfb is not None:
            xvfb.terminate()

    def fmt(v, unit="", digits=2):
        return "—" if v is None else f"{v:.{digits}f}{unit}"

    print()
    print("| Editor | Startup (no file) | Open 3 MB .tex | PSS idle, no file | PSS idle, 3 MB | Idle CPU |")
    print("|---|---:|---:|---:|---:|---:|")
    for name, empty, big in rows:
        print(
            f"| {name} | {fmt(summarise([r['startup'] for r in empty]), ' s')} "
            f"| {fmt(summarise([r['opened'] for r in big]), ' s')} "
            f"| {fmt(summarise([r['pss_mb'] for r in empty]), ' MB', 0)} "
            f"| {fmt(summarise([r['pss_mb'] for r in big]), ' MB', 0)} "
            f"| {fmt(summarise([r['idle_cpu'] for r in empty + big]), ' %')} |"
        )


if __name__ == "__main__":
    main()
