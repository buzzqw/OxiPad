"""Differential tests: the Rust LaTeX scanner against the Python reference.

The shared oracle bodies live in ``tests/test_latex_native.py``; rather than
copying them, this module loads that file and runs the same functions with
``core.pq_latex_native`` bound as the native module.
"""

from __future__ import annotations

import importlib.util
import random
from pathlib import Path

import pytest

from core import pq_latex_native as rust

_ORACLE_PATH = Path(__file__).with_name("test_latex_native.py")
_spec = importlib.util.spec_from_file_location("_latex_native_oracle", _ORACLE_PATH)
oracle = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(oracle)

SHARED_TESTS = [
    "test_native_scanner_matches_python_reference",
    "test_native_state_handles_long_random_access_prefix",
]


@pytest.mark.parametrize("name", SHARED_TESTS)
def test_rust_matches_python_reference(name):
    oracle._latex_native = rust
    getattr(oracle, name)()


# ── Corpus esteso ────────────────────────────────────────────────────────────

TRICKY = [
    b"",
    b"plain text without anything special\n",
    b"\\% not a comment\n% a comment\n",
    b"\\\\% escaped backslash then comment\n",
    b"\\\\\\% odd backslashes: percent is escaped\n",
    b"$x$ $$y$$ \\(z\\) \\[w\\]\n",
    b"$ unclosed dollar\nnext line $ closed\n",
    b"\\verb|a%b{c}| after\n",
    b"\\verb*!x y! after\n",
    b"\\begin{verbatim}\n\\section{raw} $x$ % y\n\\end{verbatim}\n",
    b"\\begin{equation}\n\\begin{split}\nx &= 1 \\\\\ny &= 2\n\\end{split}\n\\end{equation}\n",
    b"\\begin{equation}\nafter unclosed $ math\n",
    b"\\section{Title}\\label{sec:a{b}c}\\ref*{x}\n",
    b"\\cite[opt]{key} \\href{url}{text}\n",
    b"\\begin{a[b]c}\n",
    b"[option with [nested] bracket]\n[unclosed option\n",
    b"text with { braces } and } lone\n",
    b"\\unknowncommand*{arg}\n",
    b"\\@internal@command\n",
    "àèìòù € 日本語 emoji 😀 \\section{città}\n".encode(),
    b"line one\r\nline two\r\n% comment\r\n",
    b"\\begin{verbatim*}\nx\n\\end{verbatim*}\n",
    b"\\begin{Verbatim}[numbers=left]\nx\n\\end{Verbatim}\n",
    b"\\begin{minted}{rust}\nfn main() {}\n\\end{minted}\n",
    b"\\begin{equation*}\nx\n\\end{equation*}\n",
    b"\\end{equation}\n\\begin{equation}\n",
]


def _python_styles(text: bytes) -> bytes:
    return oracle._python_styles(text)


@pytest.mark.parametrize("text", TRICKY, ids=[str(i) for i in range(len(TRICKY))])
def test_style_matches_python_on_corpus(text):
    safe, styles, _checkpoints = rust.style(text, 0, len(text), "default", ())
    assert safe == 0
    assert styles == _python_styles(text)


@pytest.mark.parametrize("text", TRICKY, ids=[str(i) for i in range(len(TRICKY))])
def test_state_matches_python_on_corpus(text, monkeypatch):
    from editor import lexer_latex_custom as mod

    lexer = mod.LaTeXLexer()
    lexer._native_enabled = False
    for offset in range(0, len(text) + 1):
        mode, envs = rust.state(text, 0, offset, "default", ())
        ref_mode, ref_envs = lexer._scan_state(text, 0, offset, "default", (), False)
        assert (mode, envs) == (ref_mode, ref_envs), f"offset {offset}"


def _random_latex(rng: random.Random, size: int) -> bytes:
    atoms = [
        b"\\", b"%", b"$", b"{", b"}", b"[", b"]", b"\n", b" ", b"x", b"a",
        b"\\section", b"\\label", b"\\ref", b"\\cite", b"\\begin{equation}",
        b"\\end{equation}", b"\\begin{verbatim}", b"\\end{verbatim}",
        b"\\verb|", b"|", b"\\(", b"\\)", b"\\[", b"\\]", b"$$", b"\\%",
        b"\xc3\xa9", b"\xff", b"\x00",
    ]
    parts = []
    total = 0
    while total < size:
        atom = rng.choice(atoms)
        parts.append(atom)
        total += len(atom)
    return b"".join(parts)


def test_style_and_state_fuzz_against_python():
    from editor import lexer_latex_custom as mod

    rng = random.Random(20261209)
    lexer = mod.LaTeXLexer()
    lexer._native_enabled = False
    for _ in range(120):
        text = _random_latex(rng, rng.randint(0, 800))
        safe, styles, checkpoints = rust.style(text, 0, len(text), "default", ())
        assert safe == 0
        assert styles == _python_styles(text), text
        # Checkpoints: a subset of the newlines, in order (a newline consumed
        # inside a token span, e.g. a reference argument, emits none).  Their
        # *state* comes from the style loop, which in the Python reference (and
        # in the C++ module) can disagree with a fresh _scan_state: it is a
        # cache heuristic, not an invariant.  See docs/stato.md.
        newlines = [i + 1 for i, b in enumerate(text) if b == 0x0A]
        positions = [c[0] for c in checkpoints]
        assert positions == sorted(positions)
        assert set(positions) <= set(newlines)
        offset = rng.randint(0, len(text))
        assert rust.state(text, 0, offset, "default", ()) == lexer._scan_state(
            text, 0, offset, "default", (), False
        )


def test_state_can_start_from_checkpoint():
    text = b"% x\n\\begin{equation}\ny\n\\end{equation}\nz\n"
    checkpoint = text.index(b"y")
    mode, envs = rust.state(text, 0, checkpoint, "default", ())
    assert (mode, envs) == ("environment", ("equation",))
    mode2, envs2 = rust.state(text, checkpoint, len(text), mode, envs)
    assert (mode2, envs2) == ("default", ())


def test_clipped_window_matches_python(monkeypatch):
    from editor import lexer_latex_custom as mod

    # The Python fallback clips at 8 KB, the native at 256 KB: align them.
    monkeypatch.setattr(mod, "_MAX_STYLE_BYTES", rust.NATIVE_MAX_STYLE_BYTES)
    text = (b"$math$ \\section{x}\n% comment\n" * 20_000)[:300_000]
    lexer = mod.LaTeXLexer()
    lexer._native_enabled = False
    lexer.startStyling = lambda *_a: None
    captured = []
    lexer.setStyling = lambda length, style: captured.append((length, style))
    lexer._style_with_state(0, len(text), text)
    python_styles = bytearray()
    for length, style in captured:
        python_styles.extend([style] * length)
    safe, styles, _ = rust.style(text, 0, len(text), "default", ())
    assert safe == 0
    assert len(styles) == rust.NATIVE_MAX_STYLE_BYTES
    assert styles == bytes(python_styles[: rust.NATIVE_MAX_STYLE_BYTES])


def test_start_offset_rounds_down_to_line():
    text = b"first line\nsecond line\nthird\n"
    safe, _styles, _checkpoints = rust.style(text, 15, len(text), "default", ())
    assert safe == 11


def test_cpp_and_rust_agree_when_both_available():
    try:
        from core import _latex_native as cpp
    except ImportError:
        pytest.skip("C++ accelerator not compiled")
    rng = random.Random(7)
    for _ in range(60):
        text = _random_latex(rng, rng.randint(0, 500))
        python_styles = _python_styles(text)
        rust_out = rust.style(text, 0, len(text), "default", ())
        cpp_out = cpp.style(text, 0, len(text), "default", ())
        # The Python reference is the spec: the Rust port must match it.
        assert rust_out[1] == python_styles
        # The C++ accelerator is not the spec and has known divergences
        # (docs/divergenze.md, DIV-009): compare only where it agrees.
        if cpp_out[1] == python_styles:
            assert rust_out[1] == cpp_out[1]
            assert [tuple(c) for c in rust_out[2]] == [
                (p, m, tuple(e)) for p, m, e in cpp_out[2]
            ]


def test_cpp_known_divergence_is_documented():
    """Characterization test of DIV-009.

    The C++ accelerator does not treat ``%`` as a comment after a math-mode
    special, unlike the Python reference.  If this test starts failing, the
    C++ bug was fixed: update docs/divergenze.md and this test.
    """
    try:
        from core import _latex_native as cpp
    except ImportError:
        pytest.skip("C++ accelerator not compiled")
    text = b"$}%"
    python_styles = _python_styles(text)
    assert python_styles[2] == 4  # comment
    assert cpp.style(text, 0, len(text), "default", ())[1][2] == 5  # math
