#!/usr/bin/env python3
"""Generate the QSettings INI oracle fixture for `oxi-config`.

The fixture records, for a set of INI files:

* the exact file content (`file`), and
* what a freshly started `QSettings` returns for every key (`values`).

Reading in the same process that wrote the file is *not* a faithful oracle:
Qt keeps the written `QVariant`s in an in-process cache, so a bool comes back as
a bool. After a restart the same file yields the string `"true"`. The script
therefore spawns a child process (`--read`) to read each file fresh, exactly
like a real application start.

Value encoding in the JSON fixture (so the Rust test needs no extra deps):

    ["invalid", null]            @Invalid() -> None
    ["string", "..."]            plain string
    ["list", ["a", "b"]]          QStringList
    ["bytearray", "0102ff"]       QByteArray, hex encoded
    ["bool" | "int" | "double", "..."]   only if Qt ever returns them

Usage:

    QT_QPA_PLATFORM=offscreen python tools/oracle/gen_qsettings_fixture.py \
        [output.json]

Requires PyQt6 (the same Qt runtime as the application).
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

DEFAULT_OUTPUT = os.path.join("fixtures", "config", "qsettings.json")


def _encode(value) -> list:
    """Encodes a QSettings value into the fixture representation."""
    from PyQt6.QtCore import QByteArray

    if value is None:
        return ["invalid", None]
    if isinstance(value, bool):
        return ["bool", "true" if value else "false"]
    if isinstance(value, int):
        return ["int", str(value)]
    if isinstance(value, float):
        return ["double", repr(value)]
    if isinstance(value, str):
        return ["string", value]
    if isinstance(value, list):
        return ["list", [str(item) for item in value]]
    if isinstance(value, QByteArray):
        return ["bytearray", bytes(value).hex()]
    return ["other", repr(value)]


def _read(path: str) -> dict:
    """Reads an INI file with a fresh QSettings and returns key -> encoded."""
    from PyQt6.QtCore import QCoreApplication, QSettings

    _app = QCoreApplication([])
    settings = QSettings(path, QSettings.Format.IniFormat)
    return {key: _encode(settings.value(key)) for key in settings.allKeys()}


def _write_generated(path: str) -> None:
    """Writes representative application values with QSettings."""
    from PyQt6.QtCore import QByteArray, QCoreApplication, QSettings

    _app = QCoreApplication([])
    settings = QSettings(path, QSettings.Format.IniFormat)
    values = {
        "editor/font_size": 11,
        "editor/use_tabs": False,
        "editor/auto_indent": True,
        "editor/word_wrap": False,
        "view/tiling_edge_ratio": 0.25,
        "editor/font_family": "",
        "theme/active": "Dark",
        "file/autobackup_dir": "/home/user/My Backups",
        "latex/env_usage_counts": "{}",
        "latex/cwl_directories": [],
        "latex/cwl_dirs_many": ["/a", "/b c", "/d,e"],
        "i18n/language": None,
        "window/geometry": QByteArray(b"\x01\x02\xff\x00abc"),
        "window/state": QByteArray(b""),
        "window/fullscreen": False,
        "preview/external_viewer_command": "",
        "tricky/equals": "a=b",
        "tricky/semicolon": "a;b",
        "tricky/spaces": "  padded  ",
        "tricky/comma": "x, y",
        "tricky/quotes": 'he said "hi"',
        "tricky/backslash": "C:\\path\\to",
        "tricky/newline": "line1\nline2",
        "tricky/tab": "a\tb",
        "tricky/non_ascii": "città àèìòù 日本語",
        "tricky/at": "@foo",
        "tricky/true_string": "true",
    }
    for key, value in values.items():
        settings.setValue(key, value)
    settings.sync()


HANDCRAFTED = """\
; hand-edited file: comments, continuation, repeated sections
# hash comment at line start
top_level=before-any-section
[General]
general_key=root

[editor]
font_size=12
plain=hello
trimmed =  value with spaces
quoted="  keep  "
with_equals="x=y"
with_semi="a;b"
semi_unquoted=a;b
hash_unquoted=a#b
escaped_newline=line1\\nline2
escaped_tab=a\\tb
escaped_backslash=C:\\\\path
escaped_quote=he said \\"hi\\"
continuation=line1\\
line2
continuation_indented=line1\\
   line2
empty=
empty_quoted=""
list=a, b, c
list_quoted="a,b", c
list_spaces= one , two
at_invalid=@Invalid()
at_doubled=@@foo
at_string=@String(hello)
at_quoted_invalid="@Invalid()"
at_bytearray=@ByteArray(\\x41\\0B)
escaped_comma=a\\,b
octal=\\101
hex=\\x41
non_ascii=caffè
key%20with%20space=v
grouped\\key=nested
[editor]
repeated=second
[editor/sub]
nested=yes
[ spaced section ]
k=v
"""


def _write_handcrafted(path: str) -> None:
    with open(path, "w", encoding="utf-8", newline="\n") as handle:
        handle.write(HANDCRAFTED)


def _read_in_child(path: str) -> dict:
    """Runs `--read` in a fresh interpreter so no QSettings cache leaks."""
    result = subprocess.run(
        [sys.executable, os.path.abspath(__file__), "--read", path],
        check=True,
        capture_output=True,
        text=True,
        env=os.environ.copy(),
    )
    return json.loads(result.stdout)


def _case(name: str, path: str) -> dict:
    with open(path, encoding="utf-8", newline="") as handle:
        content = handle.read()
    return {"name": name, "file": content, "values": _read_in_child(path)}


def generate(output: str) -> None:
    with tempfile.TemporaryDirectory() as tmp:
        generated = os.path.join(tmp, "generated.conf")
        handcrafted = os.path.join(tmp, "handcrafted.conf")
        _write_generated(generated)
        _write_handcrafted(handcrafted)
        fixture = {
            "description": (
                "QSettings INI oracle. 'file' is the exact INI content; "
                "'values' is what a fresh QSettings returns for each key."
            ),
            "cases": [
                _case("generated_by_qsettings", generated),
                _case("handcrafted", handcrafted),
            ],
        }

    os.makedirs(os.path.dirname(output) or ".", exist_ok=True)
    with open(output, "w", encoding="utf-8", newline="\n") as handle:
        json.dump(fixture, handle, ensure_ascii=False, indent=2)
        handle.write("\n")
    print(f"scritta {output}")


def main(argv: list[str]) -> int:
    if len(argv) >= 3 and argv[1] == "--read":
        json.dump(_read(argv[2]), sys.stdout, ensure_ascii=False)
        return 0
    output = argv[1] if len(argv) > 1 else DEFAULT_OUTPUT
    generate(output)
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
