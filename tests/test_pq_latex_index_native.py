"""Differential tests: Rust shared index against `core/latex_index.py`."""

from __future__ import annotations

import random
from pathlib import Path

import pytest

from core import pq_latex_native as rust
from core.latex_index import IndexedSource, LatexIndex
from core.latex_parser import mask_latex_comments

SECTIONS = ["part", "chapter", "section", "subsection", "subsubsection",
            "paragraph", "subparagraph"]
PIECES = [
    "\\section{Intro}", "\\subsection{Dettagli}", "\\chapter{Cap}",
    "\\label{sec:intro}", "\\label{fig:one}", "\\label{eq:x}",
    "\\ref{sec:intro}", "\\eqref{eq:x}", "\\pageref{sec:intro}",
    "\\cite{key1}", "\\citep{key2,key3}", "\\nocite{*}",
    "\\begin{equation}x\\end{equation}", "\\begin{figure}\\end{figure}",
    "\\begin{itemize}\\item a\\end{itemize}",
    "\\newcommand{\\foo}[2][x]{#1 #2}", "\\newcommand{\\bar}{x}",
    "\\newenvironment{myenv}{}{}",
    "\\usepackage{amsmath}", "\\usepackage[utf8]{inputenc}",
    "\\hypertarget{target}{x}", "\\bibliography{refs}",
    "% commento \\label{ignored}", "testo con città", "\\textbf{grassetto}",
    "", "a & b",
]


def _line_starts(text: str) -> tuple[int, ...]:
    starts = [0]
    index = text.find("\n")
    while index >= 0:
        starts.append(index + 1)
        index = text.find("\n", index + 1)
    return tuple(starts)


def _python_source(text: str, path: Path | None = None) -> IndexedSource:
    return IndexedSource(path, text, mask_latex_comments(text), _line_starts(text))


def _normalise_item(item: dict) -> dict:
    result = {}
    for key, value in item.items():
        if key == "file" and value is None:
            continue
        result[key] = str(value) if key == "file" else value
    return result


def _normalise_items(items) -> list[dict]:
    return [_normalise_item(item) for item in items]


@pytest.mark.parametrize("seed", range(20))
def test_random_index_matches_python(seed):
    rng = random.Random(seed)
    for _ in range(10):
        texts = ["\n".join(rng.choice(PIECES) for _ in range(rng.randrange(0, 20)))
                 for _ in range(rng.randrange(1, 4))]
        python_sources = [_python_source(text) for text in texts]
        expected = LatexIndex(python_sources, None)
        native = rust.Index([(None, text) for text in texts], None)
        actual = native.to_dict()

        for field in ("definitions", "references", "duplicates", "unused",
                      "undefined", "sections", "custom_declarations",
                      "citation_occurrences"):
            assert _normalise_items(actual[field]) == _normalise_items(
                getattr(expected, field)), (field, texts)
        for field in ("packages", "custom_environments", "hypertargets",
                      "citation_references", "bibtex_keys", "labels"):
            assert set(actual[field]) == set(getattr(expected, field)), (field, texts)
        assert actual["custom_commands"] == list(expected.custom_commands), texts
        assert (actual["custom_command_completions"]
                == list(expected.custom_command_completions)), texts
        assert actual["label_contexts"] == list(expected.label_contexts), texts
        assert set(native.document_words()) == set(expected.document_words), texts


def test_index_with_paths_and_bibliography(tmp_path):
    main = tmp_path / "main.tex"
    chapter = tmp_path / "chapter.tex"
    bib = tmp_path / "refs.bib"
    chapter.write_text("\\section{Cap}\\label{sec:cap}\\cite{key1}\n", encoding="utf-8")
    bib.write_text("@book{key1,\n  title = {Titolo}\n}\n", encoding="utf-8")
    main_text = ("\\documentclass{article}\n\\input{chapter}\n"
                 "\\bibliography{refs}\n")
    main.write_text(main_text, encoding="utf-8")

    python_sources = [
        _python_source(main_text, main),
        _python_source(chapter.read_text(encoding="utf-8"), chapter),
    ]
    expected = LatexIndex(python_sources, main)
    native = rust.Index(
        [(str(main), main_text), (str(chapter), chapter.read_text(encoding="utf-8"))],
        str(main))
    actual = native.to_dict()

    assert _normalise_items(actual["definitions"]) == _normalise_items(expected.definitions)
    assert set(actual["bibtex_keys"]) == set(expected.bibtex_keys)
    assert set(native.current_document_words(str(main))) == set(
        expected.current_document_words)


def test_native_index_exposes_paths_and_reuses_the_cache(tmp_path):
    from core.latex_index import get_latex_index

    main = tmp_path / "main.tex"
    chapter = tmp_path / "chapter.tex"
    main.write_text("\\documentclass{article}\\input{chapter}\n", encoding="utf-8")
    chapter.write_text("\\section{Cap}\\label{sec:cap}\n", encoding="utf-8")

    index = get_latex_index(main.read_text(encoding="utf-8"), main)
    assert index is get_latex_index(main.read_text(encoding="utf-8"), main)
    paths = {source.path for source in index.sources if source.path is not None}
    for field in ("definitions", "references", "sections",
                  "custom_declarations", "citation_occurrences"):
        for item in getattr(index, field):
            if "file" in item:
                assert isinstance(item["file"], Path), (field, item)
                assert item["file"] in paths, (field, item)
    assert all(isinstance(issue.get("file", main), Path)
               for issue in index.balance_issues)
