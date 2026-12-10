#!/usr/bin/env python3
"""Genera `crates/oxi-desktop/src/icons.rs` da `fixtures/ui/icons/index.json`.

Le icone sono embeddate nel binario: il guscio non dipende dal repository a
runtime.  `--check` non scrive e fallisce se il file e' stale.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
INDEX = ROOT / "fixtures" / "ui" / "icons" / "index.json"
OUT = ROOT / "crates" / "oxi-desktop" / "src" / "icons.rs"


def render() -> str:
    data = json.loads(INDEX.read_text(encoding="utf-8"))
    files: list[str] = []
    file_ids: dict[str, int] = {}
    entries: list[tuple[str, int]] = []
    for icon in data["icons"]:
        name = icon["file"]
        if name not in file_ids:
            file_ids[name] = len(files)
            files.append(name)
        entries.append(("\x1f".join(icon["path"]), file_ids[name]))

    lines = [
        "//! Generato da tools/oracle/gen_menu_icons_rs.py. Non editare a mano.",
        "",
        "pub static FILES: &[&[u8]] = &[",
    ]
    lines.extend(
        f'    include_bytes!("../../../fixtures/ui/icons/{name}"),'
        for name in files
    )
    lines.extend(["];", "", "pub static ENTRIES: &[(&str, usize)] = &["])
    for key, index in entries:
        escaped = key.replace("\\", "\\\\").replace('"', '\\"')
        lines.append(f'    ("{escaped}", {index}),')
    lines.extend(["];", ""])
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    rendered = render()
    if args.check:
        if not OUT.exists() or OUT.read_text(encoding="utf-8") != rendered:
            print(f"stale: {OUT}", file=sys.stderr)
            return 1
        print(f"ok: {OUT}")
    else:
        OUT.write_text(rendered, encoding="utf-8")
        print(f"scritto {OUT}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
