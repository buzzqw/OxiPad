#!/usr/bin/env python3
"""Build a wheel with the precompiled Rust extension modules.

The wheel must be installable without a Rust toolchain.  This script builds the
workspace, copies each PyO3 cdylib into ``core/`` with the interpreter's
extension suffix, then lets setuptools pack the pure-Python tree.

Usage::

    python tools/build_wheel.py            # build in dist/
    python tools/build_wheel.py --no-build # reuse target/release artifacts
"""

from __future__ import annotations

import argparse
import shutil
import subprocess
import sys
import sysconfig
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MODULES = [
    "pq_bibtex_native",
    "pq_build_native",
    "pq_crypto_native",
    "pq_cwl_native",
    "pq_encoding_native",
    "pq_latex_native",
    "pq_latex_project_native",
    "pq_regex_native",
    "pq_search_native",
    "pq_syntax_native",
]


def artifact(module: str) -> Path:
    target = ROOT / "target" / "release"
    candidates = [
        target / f"lib{module}.so",
        target / f"{module}.dll",
        target / f"lib{module}.dylib",
    ]
    for candidate in candidates:
        if candidate.is_file():
            return candidate
    raise SystemExit(
        f"missing {module} in {target}; run 'cargo build --release --workspace'")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--no-build", action="store_true")
    args = parser.parse_args()

    if not args.no_build:
        subprocess.run(
            [
                "cargo", "build", "--release", "--workspace",
                # I crate UI non producono moduli Python e porterebbero
                # iced/GPUI nella build del wheel.
                "--exclude", "oxi-desktop",
                "--exclude", "oxi-editor-view",
            ],
            cwd=ROOT, check=True)

    suffix = sysconfig.get_config_var("EXT_SUFFIX") or ".so"
    for module in MODULES:
        destination = ROOT / "core" / f"{module}{suffix}"
        shutil.copy2(artifact(module), destination)
        print(f"installed {destination.relative_to(ROOT)}")

    subprocess.run(
        [sys.executable, "-m", "build", "--wheel"],
        cwd=ROOT, check=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
