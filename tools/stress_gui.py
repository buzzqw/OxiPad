#!/usr/bin/env python3
"""GUI stress campaign (see docs/bench/stress.md): corrupt config,
hostile documents, external modification, SIGKILL + relaunch, and
second-instance handover, driven under a private Xvfb display.
Usage: python3 tools/stress_gui.py  (needs Xvfb + xdotool)."""
import os, signal, subprocess, time, shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BASE = Path("/tmp/opencode/stress")
XVFB = ":93"
BIN = str(Path.home() / ".local/bin/oxipad")
results = []

def log(name, ok, detail=""):
    results.append((name, ok, detail))
    print(f"{'PASS' if ok else 'FAIL'}  {name}  {detail}", flush=True)

def wait_window(timeout=20):
    env = {**os.environ, "DISPLAY": XVFB}
    t0 = time.monotonic()
    while time.monotonic() - t0 < timeout:
        out = subprocess.run(["xdotool", "search", "--onlyvisible", "--name", "OxiPad|SADE|OBSS|stress"],
                             capture_output=True, text=True, env=env).stdout.strip()
        if out:
            return True
        time.sleep(0.1)
    return False

def launch(name, home, args):
    home.mkdir(parents=True, exist_ok=True)
    env = {**os.environ, "DISPLAY": XVFB, "OXIPAD_HOME": str(home)}
    err = open(BASE / f"{name}.log", "wb")
    p = subprocess.Popen([BIN, *args], env=env, stdout=err, stderr=err, start_new_session=True)
    return p, err

def alive(p):
    return p.poll() is None

def stop(p, sig=signal.SIGTERM):
    if alive(p):
        try: os.killpg(p.pid, sig)
        except ProcessLookupError: pass
    try: p.wait(timeout=5)
    except subprocess.TimeoutExpired:
        try: os.killpg(p.pid, signal.SIGKILL)
        except ProcessLookupError: pass
        p.wait(timeout=5)

def key(*keys):
    env = {**os.environ, "DISPLAY": XVFB}
    for k in keys:
        subprocess.run(["xdotool", "key", k], env=env, capture_output=True)
        time.sleep(0.05)

def type_text(text):
    env = {**os.environ, "DISPLAY": XVFB}
    subprocess.run(["xdotool", "type", "--delay", "5", text], env=env, capture_output=True)

def panics(name):
    txt = (BASE / f"{name}.log").read_text(errors="replace")
    return "panicked" in txt or "thread '" in txt and "panicked" in txt

if BASE.exists(): shutil.rmtree(BASE)
BASE.mkdir(parents=True)

# --- hostile files ---
h = BASE / "files"; h.mkdir()
(h / "vuoto.tex").write_bytes(b"")
(h / "binario.bin").write_bytes(bytes(range(256)) * 64)
(h / "utf8_invalido.tex").write_bytes(b"\\section{Caf\xe9} \xff\xfe\x80abc\n")
(h / "nul.tex").write_bytes(b"a\x00b\x00\x00c\n" * 1000)
(h / "riga_enorme.tex").write_text("x" * 5_000_000 + "\n")
(h / "tante_righe.tex").write_text("".join(f"riga {i} \\textbf{{x}}\n" for i in range(200_000)))
(h / "solo_crlf.tex").write_bytes(b"\r\n" * 5000)
(h / "senza_permessi.tex").write_text("segreto\n")
os.chmod(h / "senza_permessi.tex", 0)

xvfb = subprocess.Popen(["Xvfb", XVFB, "-screen", "0", "1600x1000x24"],
                        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(2)
try:
    # A: corrupt settings
    home = BASE / "home-corrupt"; (home / "config").mkdir(parents=True)
    (home / "config" / "settings.toml").write_bytes(b"\xff\xfe [[[ garbage = = =\n\x00\x01")
    p, _ = launch("corrupt", home, [])
    ok = wait_window() and alive(p)
    time.sleep(2)
    log("A config corrotta", ok and alive(p), f"alive={alive(p)} panic={panics('corrupt')}")
    stop(p)

    # B: hostile documents all together
    files = [str(h / f) for f in ["vuoto.tex","binario.bin","utf8_invalido.tex","nul.tex","riga_enorme.tex","tante_righe.tex","solo_crlf.tex"]]
    home = BASE / "home-hostile"
    p, _ = launch("hostile", home, files)
    ok = wait_window() and alive(p)
    time.sleep(3)
    key("ctrl+End"); type_text("STRESS"); key("ctrl+Home"); key("ctrl+z"); key("ctrl+z")
    time.sleep(2)
    log("B documenti ostili + editing", alive(p), f"win={ok} panic={panics('hostile')}")
    if alive(p):
        subprocess.run(["xdotool","key","ctrl+q"], env={**os.environ,"DISPLAY":XVFB}, capture_output=True)
        time.sleep(1)
    stop(p)

    # B2: unreadable file + nonexistent + directory as args
    p, _ = launch("hostile2", BASE / "home-hostile2", [str(h / "senza_permessi.tex"), str(h / "inesistente.tex"), str(h)])
    ok = wait_window(timeout=15)
    time.sleep(2)
    log("B2 file illeggibile/inesistente/dir", alive(p), f"win={ok} panic={panics('hostile2')}")
    stop(p)

    # C: external modification while open, then type + save
    target = h / "esterno.tex"; target.write_text("contenuto originale\n")
    p, _ = launch("esterno", BASE / "home-esterno", [str(target)])
    ok = wait_window() and alive(p)
    time.sleep(2)
    target.write_text("contenuto CAMBIATO esternamente, piu lungo\n")
    time.sleep(2)
    key("ctrl+End"); type_text("X")
    time.sleep(1)
    key("ctrl+s")
    time.sleep(2)
    content = target.read_text(errors="replace")
    log("C modifica esterna + salva", alive(p), f"alive={alive(p)} salvato={content!r:.120} panic={panics('esterno')}")
    stop(p)

    # D: kill -9 and relaunch (session restore)
    home = BASE / "home-kill"
    p, _ = launch("kill", home, [str(ROOT / "samples" / "SADE.tex")])
    ok = wait_window() and alive(p)
    if alive(p): os.killpg(p.pid, signal.SIGKILL)
    p.wait(timeout=5)
    time.sleep(1)
    p2, _ = launch("kill2", home, [])
    ok2 = wait_window() and alive(p2)
    time.sleep(2)
    log("D SIGKILL + rilancio", alive(p2), f"win={ok2} panic1={panics('kill')} panic2={panics('kill2')}")
    stop(p2)

    # E: second instance handover (launch again while first runs)
    home = BASE / "home-doppia"
    p, _ = launch("doppia1", home, [str(h / "vuoto.tex")])
    wait_window(); time.sleep(2)
    p2, _ = launch("doppia2", home, [str(h / "nul.tex")])
    try: p2.wait(timeout=10); handover_exited = p2.returncode == 0
    except subprocess.TimeoutExpired: handover_exited = False
    time.sleep(1)
    log("E seconda istanza (handover)", alive(p) and handover_exited, f"primo={alive(p)} secondo_uscito={handover_exited} rc={p2.poll()} panic={panics('doppia1') or panics('doppia2')}")
    stop(p); 
    if alive(p2): stop(p2)
finally:
    xvfb.terminate()
os.chmod(h / "senza_permessi.tex", 0o644)
print("\n== RIEPILOGO ==")
for n, ok, d in results: print(f"{'PASS' if ok else 'FAIL'} {n}: {d}")
