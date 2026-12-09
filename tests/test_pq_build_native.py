"""Differential tests: the Rust build-command expansion against Python.

Covers `_expand_vars`, `_expand_shell_vars`, `_quote_shell_value` and
`_command_needs_shell` from ``core/build_manager.py``.
"""

from __future__ import annotations

import random
from pathlib import Path

import pytest

from core import build_manager, pq_build_native as rust


@pytest.fixture(autouse=True)
def _pure_python(monkeypatch):
    monkeypatch.setattr(build_manager, "_native", None)


@pytest.fixture
def bm():
    return build_manager.BuildManager()


PATHS = [
    None,
    Path("/home/u/doc/main.tex"),
    Path("a.tex"),
    Path("/tmp/with space/città.tex"),
    Path("/x/y/"),
    Path("/x/y/noext"),
    Path("dir/sub/file.tar.gz"),
]

COMMANDS = [
    "${FILE}",
    "$(FILE) ${DIR}/${BASENAME}${EXT}",
    "latexmk -pdf ${FILE} -outdir=${OUTDIR}",
    "${ROOT} ${LINE}:${COL}",
    "echo ${UNKNOWN} ${FILE}",
    "${FILE}${FILE}",
    "",
]


def _call(bm, command, path, quote_paths, windows):
    return (
        command,
        str(path) if path else None,
        1,
        1,
        "/out dir" if quote_paths else None,
        "/root/main.tex",
        quote_paths,
        windows,
    )


@pytest.mark.parametrize("path", PATHS, ids=lambda p: str(p))
@pytest.mark.parametrize("command", COMMANDS, ids=range(len(COMMANDS)))
def test_expand_vars_matches_python(bm, path, command):
    for quote_paths in (False, True):
        for windows in (False, True):
            expected = bm._expand_vars(
                command,
                path,
                None,
                Path("/out dir") if quote_paths else None,
                Path("/root/main.tex"),
                quote_paths=quote_paths,
            )
            actual = rust.expand_vars(*_call(bm, command, path, quote_paths, windows))
            if windows:
                # Python uses the real platform (Linux) for quoting.
                continue
            assert actual == expected, (command, path, quote_paths)


@pytest.mark.parametrize("path", PATHS, ids=lambda p: str(p))
def test_expand_shell_vars_matches_python(bm, path):
    for command in COMMANDS:
        expected = bm._expand_shell_vars(
            command, path, None, Path("/out dir"), Path("/root/main.tex")
        )
        actual = rust.expand_shell_vars(
            command,
            str(path) if path else None,
            1,
            1,
            "/out dir",
            "/root/main.tex",
            False,
        )
        assert actual == expected, (command, path)


def test_quote_shell_value_matches_python():
    for value in ["", "abc", "a b", "it's", "a\"b", "città", "$x", "*", "a\nb"]:
        assert rust.quote_shell_value(value, False) == build_manager.BuildManager._quote_shell_value(value)


def test_command_needs_shell_matches_python():
    rng = random.Random(20261209)
    atoms = [
        "latexmk", " ", "${FILE}", "$(DIR)", "$", "$(", "${", "}", ")", "&&", "||",
        "|", ";", "<", ">", "`", "\n", "*", "?", "[", "]", "a", "é", "-pdf",
        "${LOWER}", "echo",
    ]
    commands = ["".join(rng.choice(atoms) for _ in range(rng.randint(0, 12))) for _ in range(500)]
    for command in commands:
        assert rust.command_needs_shell(command) == build_manager._command_needs_shell(
            command
        ), command
