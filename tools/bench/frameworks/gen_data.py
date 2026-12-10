#!/usr/bin/env python3
"""Genera i file del benchmark UI: righe fisse da 64 byte.

Uso::

    python tools/bench/frameworks/gen_data.py /home/andres/oxi-bench-data
"""

from __future__ import annotations

import os
import sys
from pathlib import Path

LINE = (b"0123456789abcdefghijklmnopqrstuvwxyz ABCDEFGHIJKLMNOPQRSTUVWXYZ 0123456789"[:63] + b"\n")
SIZES = {"100k": 100_000 * 64, "1g": 1 << 30, "2g": 2 << 30, "4g": 4 << 30}


def main() -> int:
    target = Path(sys.argv[1] if len(sys.argv) > 1 else "/tmp/oxi-bench-data")
    target.mkdir(parents=True, exist_ok=True)
    chunk = LINE * 16384
    for name, size in SIZES.items():
        path = target / f"bench-{name}.txt"
        if path.exists() and path.stat().st_size == size:
            print(f"esiste {path}")
            continue
        with path.open("wb") as handle:
            left = size
            while left:
                piece = chunk[: min(len(chunk), left)]
                handle.write(piece)
                left -= len(piece)
        print(f"scritto {path} ({os.path.getsize(path)} byte)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
