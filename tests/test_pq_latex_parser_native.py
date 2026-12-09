"""Differential tests: the Rust LaTeX primitives against the Python reference.

Covers `is_latex_escaped`, `mask_latex_comments`, `strip_latex_comments` and
`read_latex_group` from ``core/latex_parser.py``.  The Python implementation is
forced back to pure Python (``_native = None``) and compared with the kernel.
"""

from __future__ import annotations

import random
from pathlib import Path

import pytest

from core import latex_parser, pq_latex_native as rust

ROOT = Path(__file__).resolve().parents[1]

CORPUS = [
    "",
    "plain text",
    "a % comment\nb",
    "% solo commento",
    r"\% escaped % real",
    r"\\% comment after double slash",
    r"\url{http://x/%20y} % real",
    r"\href{http://a/%20}{t} % real",
    r"\verb|50%| % real",
    r"\verb*+a%b+ % real",
    "\\begin{verbatim}\n% literal\n\\end{verbatim}\n% real",
    "\\begin{Verbatim}[x]\n% literal\n\\end{Verbatim}",
    "\\begin{lstlisting}\n% literal\n\\end{lstlisting} % real",
    "{a{b}c}",
    "{a\\}b}",
    "{a % }\nb}",
    "[a[b]c]",
    "[unclosed",
    "{unclosed",
    "é{àb} 日本語 {x}",
    "{a\\\\{b}}",
    "\\verb|é|{x}",
    "{x} tail % y\n{z}",
]


@pytest.fixture(autouse=True)
def _pure_python(monkeypatch):
    monkeypatch.setattr(latex_parser, "_native", None)


def _compare(text: str) -> None:
    for position in range(len(text) + 1):
        assert rust.is_latex_escaped(text, position) == latex_parser.is_latex_escaped(
            text, position
        ), (text, position)
    assert rust.mask_latex_comments(text) == latex_parser.mask_latex_comments(text)
    assert rust.strip_latex_comments(text) == latex_parser.strip_latex_comments(text)
    for start in range(len(text) + 1):
        for opening in ("{", "["):
            assert rust.read_latex_group(text, start, opening) == (
                latex_parser.read_latex_group(text, start, opening)
            ), (text, start, opening)


@pytest.mark.parametrize("text", CORPUS, ids=range(len(CORPUS)))
def test_corpus_matches_python(text):
    _compare(text)


@pytest.mark.parametrize(
    "path",
    [
        ROOT / "core" / "latex_parser.py",
        ROOT / "MANUAL_IT.md",
        ROOT / "native" / "latex_native.cpp",
    ],
    ids=lambda p: p.name,
)
def test_real_files(path):
    text = path.read_text(encoding="utf-8", errors="replace")
    assert rust.mask_latex_comments(text) == latex_parser.mask_latex_comments(text)
    assert rust.strip_latex_comments(text) == latex_parser.strip_latex_comments(text)
    for start in (0, 100, 1000, len(text) // 2):
        assert rust.read_latex_group(text, start, "{") == latex_parser.read_latex_group(
            text, start, "{"
        )


def _random_latex(rng: random.Random) -> str:
    atoms = [
        "{", "}", "[", "]", "\\", "%", "\n", " ", "a", "é", "日", "$",
        r"\verb|", "|", r"\url{", r"\begin{verbatim}", r"\end{verbatim}",
        "%20", "\\\\", "\\%",
    ]
    return "".join(rng.choice(atoms) for _ in range(rng.randint(0, 40)))


def test_fuzz_matches_python():
    rng = random.Random(20261209)
    for _ in range(200):
        _compare(_random_latex(rng))


# ── scan_annotations ─────────────────────────────────────────────────────────

def test_command_sets_match_python():
    sets = dict(rust.command_sets())
    assert set(sets["label"]) == latex_parser._LABEL_COMMANDS
    assert set(sets["reference"]) == latex_parser._REFERENCE_COMMANDS
    assert set(sets["multi_reference"]) == latex_parser._MULTI_REFERENCE_COMMANDS
    assert set(sets["opaque_group"]) == latex_parser._OPAQUE_GROUP_COMMANDS
    assert set(sets["verbatim"]) == latex_parser._VERBATIM_COMMANDS
    assert set(sets["opaque_environments"]) == latex_parser._OPAQUE_ENVIRONMENTS
    assert set(sets["citation"]) == latex_parser._CITATION_COMMANDS


def _annotation_summary(spans):
    return (
        [(t["kind"], t["key"], t["start"], t["end"], t["command_start"]) for t in spans.tokens],
        [(c["key"], c["start"], c["end"], c["command_start"], c["line"], c["column"]) for c in spans.citations],
    )


ANNOTATION_CORPUS = [
    "",
    r"\label{a} \ref{b} \eqref{c} \cref{d,e} \crefrange{f}{g}",
    r"\cite{x} \citep{y,z} \textcite{w} \parencites[a]{k}[b]{l,m}",
    "% \\label{commented}\n\\label{real}",
    r"\verb|\label{verb}| \url{http://x/\ref{y}} \href{http://x/%20}{t}",
    "\\begin{verbatim}\n\\label{no}\n\\end{verbatim}\n\\label{yes}",
    r"\hyperref[target,other]{text} \label{after}",
    "àè\\label{città} 日本語 \\cite{chiave}",
    r"\texttt{\label{inside}} \emph{x} \mbox{y}",
    "\\\\label{escaped} \\\\% comment\n\\label{ok}",
    "line1\nline2 \\cite{a}\nline3",
    r"\begin{comment}\n\label{hidden}\n\end{comment}\label{visible}",
    r"\mintinline{python}{x = \label{y}} \lstinline[opt]{z}",
]


@pytest.mark.parametrize("text", ANNOTATION_CORPUS, ids=range(len(ANNOTATION_CORPUS)))
def test_scan_annotations_matches_python(text):
    expected = _annotation_summary(latex_parser.scan_annotations(text))
    actual = rust.scan_annotations(text, True, True)
    assert (actual[0], actual[1]) == expected


def test_scan_annotations_real_files_and_fuzz():
    rng = random.Random(777)
    texts = [
        (ROOT / "core" / "latex_parser.py").read_text(encoding="utf-8"),
        (ROOT / "MANUAL_IT.md").read_text(encoding="utf-8"),
    ]
    atoms = [
        r"\label{", r"\ref{", r"\cite{", "\\", "%", "{", "}", ",", "\n", " ", "a",
        r"\verb|", "|", r"\begin{verbatim}", r"\end{verbatim}", r"\url{", r"\hyperref[",
    ]
    for _ in range(300):
        texts.append("".join(rng.choice(atoms) for _ in range(rng.randint(0, 50))))
    for text in texts:
        expected = _annotation_summary(latex_parser.scan_annotations(text))
        actual = rust.scan_annotations(text, True, True)
        assert (actual[0], actual[1]) == expected, text[:80]


# ── latex_tokenizer ─────────────────────────────────────────────────────────

def _document_summary(spans):
    return (
        [(s.kind, s.name, s.offset) for s in spans.sections],
        set(spans.packages),
        [(c.name, c.offset, c.arguments, c.has_default) for c in spans.custom_commands],
        [(e.name, e.offset) for e in spans.custom_environments],
        set(spans.hypertargets),
        list(spans.bibliography_references),
    )


def test_scan_document_matches_python(monkeypatch):
    from core import latex_tokenizer

    rng = random.Random(99)
    atoms = [
        r"\section{", r"\section[", r"\subsection*{", "]", "{", "}", ",", "\\", "%",
        "\n", " ", "a", "é", r"\usepackage[", r"\usepackage{", r"\documentclass[",
        r"\newcommand{\foo}", r"\newcommand{\foo}[2][x]", r"\def\bar", r"\let\x",
        r"\newenvironment{env}", r"\hypertarget{", r"\bibliography{", r"\addbibresource{",
        r"\begin{document}", r"\cite{", "@article{",
    ]
    texts = [
        (ROOT / "core" / "latex_tokenizer.py").read_text(encoding="utf-8"),
        (ROOT / "MANUAL_IT.md").read_text(encoding="utf-8"),
    ]
    for _ in range(300):
        texts.append("".join(rng.choice(atoms) for _ in range(rng.randint(0, 60))))

    for text in texts:
        expected = _document_summary(latex_tokenizer.scan_document(text))
        actual = _document_summary_rust(rust.scan_document(text))
        assert actual == expected, text[:80]
        assert set(rust.scan_used_packages(text)) == latex_tokenizer.scan_used_packages(text)
        assert {p: set(o) for p, o in rust.scan_package_options(text)} == (
            latex_tokenizer.scan_package_options(text)
        )
        assert set(rust.scan_bib_entries(text)) == latex_tokenizer.scan_bib_entries(text)
        assert set(rust.scan_citation_keys(text)) == latex_tokenizer.scan_citation_keys(text)


def _document_summary_rust(raw):
    sections, packages, commands, environments, hypertargets, bibliography = raw
    return (
        [tuple(s) for s in sections],
        set(packages),
        [tuple(c) for c in commands],
        [tuple(e) for e in environments],
        set(hypertargets),
        list(bibliography),
    )
