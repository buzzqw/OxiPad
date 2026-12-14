#!/usr/bin/env python3
"""Incrementa di 1 la patch della versione del workspace (X.Y.Z -> X.Y.Z+1).

La versione vive in un solo posto, ``[workspace.package].version`` di
``Cargo.toml``; i crate la ereditano con ``version.workspace = true``.
Lo script aggiorna anche ``Cargo.lock`` per i crate membri, così l'albero
resta pulito dopo ogni commit.
"""

from __future__ import annotations

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
CARGO = ROOT / "Cargo.toml"
LOCK = ROOT / "Cargo.lock"

SECTION = re.compile(r"(?ms)^\[workspace\.package\]\s*\n(.*?)(?=^\[|\Z)")
VERSION = re.compile(r'(?m)^(version\s*=\s*)"([^"]+)"')


def fail(message: str) -> None:
    sys.stderr.write(f"bump_version: {message}\n")
    raise SystemExit(1)


def current_version(text: str) -> str:
    section = SECTION.search(text)
    if section is None:
        fail("sezione [workspace.package] assente in Cargo.toml")
    version = VERSION.search(section.group(1))
    if version is None:
        fail("version assente in [workspace.package]")
    return version.group(2)


def bump_version(text: str, new: str) -> str:
    section = SECTION.search(text)
    assert section is not None
    body = VERSION.sub(lambda match: f'{match.group(1)}"{new}"', section.group(1), count=1)
    return text[: section.start(1)] + body + text[section.end(1) :]


def member_names() -> set[str]:
    names: set[str] = set()
    for manifest in sorted((ROOT / "crates").glob("*/Cargo.toml")):
        match = re.search(r'(?m)^name\s*=\s*"([^"]+)"', manifest.read_text(encoding="utf-8"))
        if match:
            names.add(match.group(1))
    return names


def update_lock(new: str, names: set[str]) -> None:
    lines = LOCK.read_text(encoding="utf-8").splitlines(keepends=True)
    for index, line in enumerate(lines):
        name = re.fullmatch(r'name = "([^"]+)"\n', line)
        if name is None or name.group(1) not in names:
            continue
        if index + 1 < len(lines) and re.fullmatch(r'version = "[^"]+"\n', lines[index + 1]):
            lines[index + 1] = f'version = "{new}"\n'
    LOCK.write_text("".join(lines), encoding="utf-8")


def main() -> None:
    text = CARGO.read_text(encoding="utf-8")
    current = current_version(text)
    match = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)(.*)", current)
    if match is None:
        fail(f"versione non valida: {current}")
    major, minor, patch, suffix = match.groups()
    new = f"{major}.{minor}.{int(patch) + 1}{suffix}"

    CARGO.write_text(bump_version(text, new), encoding="utf-8")
    update_lock(new, member_names())
    print(new)


if __name__ == "__main__":
    main()
