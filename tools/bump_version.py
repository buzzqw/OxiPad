#!/usr/bin/env python3
"""Incrementa di 1 la patch della versione in ``VERSION`` (X.Y.Z -> X.Y.Z+1).

La versione dell'applicazione vive in un solo file, ``VERSION``, letta dal
build script di ``oxi-desktop``. I manifest dei crate restano a una versione
fissa: così un bump di versione non invalida la cache di compilazione di tutti
i crate, ma solo ``oxi-desktop``.
"""

from __future__ import annotations

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
VERSION = ROOT / "VERSION"


def main() -> None:
    current = VERSION.read_text(encoding="utf-8").strip()
    match = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)(.*)", current)
    if match is None:
        sys.stderr.write(f"bump_version: versione non valida in VERSION: {current}\n")
        raise SystemExit(1)
    major, minor, patch, suffix = match.groups()
    new = f"{major}.{minor}.{int(patch) + 1}{suffix}"
    VERSION.write_text(new + "\n", encoding="utf-8")
    print(new)


if __name__ == "__main__":
    main()
