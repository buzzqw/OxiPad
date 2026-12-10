"""Differential tests: `oxi-latex-project` against `core/latex_project.py`.

The Rust crate is the target; this file only pins it to the 2.3.0 oracle while
the Python implementation still exists.
"""

from __future__ import annotations

from pathlib import Path

import pytest

from core import latex_project as py
from core import pq_latex_project_native as rust


def test_magic_comments_match_python():
    cases = [
        "% !TeX program = pdflatex\n",
        "% !TEX TS-program = XeLaTeX.exe\n",
        "%!TEX program= lualatex \n",
        "% !TeX spellcheck = it_IT\n",
        "% !TEX spellcheck = en-GB\n",
        "% !BIB program = biber\n",
        "% !BIB program = BibTeX\n",
        "% !BIB program = bibtex8\n",
        "% !TEX program =\n",
        "\\documentclass{article}\n",
        "",
        None,
    ]
    for content in cases:
        assert rust.detect_latex_program(content) == py.detect_latex_program(content)
        assert (rust.detect_bibliography_program(content)
                == py.detect_bibliography_program(content))
        assert (rust.detect_spellcheck_language(content)
                == py.detect_spellcheck_language(content))


def test_relative_paths_and_output_match_python(tmp_path):
    for reference in ["a/b.tex", "../main.tex", "/tmp/x.tex", "noext",
                      "chapters/intro.v2", "~"]:
        assert (rust.resolve_relative_path(str(tmp_path), reference)
                == str(py.resolve_relative_path(tmp_path, reference)))
        if reference != "~":
            assert (rust.get_output_directory(str(tmp_path / "main.tex"), reference)
                    == str(py.get_output_directory(tmp_path / "main.tex", reference)))
    main = tmp_path / "main.tex"
    assert rust.expected_pdf_path(str(main)) == str(py.expected_pdf_path(main))
    assert (rust.expected_pdf_path(str(main), "build")
            == str(py.expected_pdf_path(main, "build")))


def _write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def test_root_marker_and_standalone_document(tmp_path):
    main = tmp_path / "main.tex"
    _write(main, "\\documentclass{article}\n\\begin{document}"
                 "\\input{chapters/a}\n\\end{document}\n")
    chapter = tmp_path / "chapters" / "a.tex"
    _write(chapter, "% !TeX root = ../main.tex\ncapitolo\n")
    assert (rust.resolve_project_root(str(chapter), None)
            == str(py.resolve_project_root(chapter)))

    standalone = tmp_path / "alone.tex"
    _write(standalone, "\\documentclass{book}\n")
    assert (rust.resolve_project_root(str(standalone), None)
            == str(py.resolve_project_root(standalone)))

    # Live content wins over the file on disk.
    live = tmp_path / "live.tex"
    _write(live, "niente\n")
    content = "% !TEX root = main.tex\n"
    assert (rust.resolve_project_root(str(live), content)
            == str(py.resolve_project_root(live, content)))


def test_subfiles_and_latexmkrc(tmp_path):
    main = tmp_path / "book.tex"
    _write(main, "\\documentclass{book}\n")
    sub = tmp_path / "sub" / "chapter.tex"
    _write(sub, "\\documentclass[../book.tex]{subfiles}\n")
    assert (rust.resolve_project_root(str(sub), None)
            == str(py.resolve_project_root(sub)))

    latexmk_dir = tmp_path / "latexmk"
    _write(latexmk_dir / "root.tex", "\\documentclass{article}\n")
    _write(latexmk_dir / "chapter.tex", "testo\n")
    _write(latexmk_dir / ".latexmkrc", "root_filename = 'root.tex'\n")
    current = latexmk_dir / "chapter.tex"
    assert (rust.resolve_project_root(str(current), "testo\n")
            == str(py.resolve_project_root(current, "testo\n")))


def test_collect_included_files_matches_python(tmp_path):
    main = tmp_path / "main.tex"
    _write(main, "\\documentclass{article}\n"
                 "% \\input{commented}\n"
                 "\\input{chapters/a}\n"
                 "\\include{chapters/b.tex}\n"
                 "\\subfile{sub}\n")
    _write(tmp_path / "chapters" / "a.tex", "\\input{nested/c}\n")
    _write(tmp_path / "chapters" / "nested" / "c.tex", "c\n")
    _write(tmp_path / "chapters" / "b.tex", "b\n")
    _write(tmp_path / "sub.tex", "s\n")
    _write(tmp_path / "commented.tex", "no\n")
    expected = [str(path) for path in py.collect_included_files(main)]
    assert rust.collect_included_files(str(main)) == expected

    _write(tmp_path / "import" / "main2.tex",
           "\\import{parts/}{x}\n\\includefrom{other/}{y}\n")
    _write(tmp_path / "import" / "parts" / "x.tex", "x\n")
    _write(tmp_path / "import" / "other" / "y.tex", "y\n")
    main2 = tmp_path / "import" / "main2.tex"
    assert (rust.collect_included_files(str(main2))
            == [str(path) for path in py.collect_included_files(main2)])


def test_include_depth_limit_matches_python(tmp_path):
    chain = tmp_path / "chain"
    for index in range(4):
        body = f"\\input{{f{index + 1}}}\n" if index < 3 else "end\n"
        _write(chain / f"f{index}.tex", body)
    root = chain / "f0.tex"
    for depth in (0, 1, 2, 10):
        assert (rust.collect_included_files(str(root), depth)
                == [str(path) for path in py.collect_included_files(root, depth)])


def test_source_encoding_markers_match_python(tmp_path):
    cases = {
        "plain.tex": b"\\documentclass{article}\n",
        "bom.tex": b"\xef\xbb\xbf\\documentclass{article}\n",
        "utf16.tex": b"\xff\xfe\\documentclass{article}\n",
        "latin.tex": b"% !TeX encoding = latin1\n",
        "coding.tex": b"# -*- coding: utf8 -*-\n",
        "ansi.tex": b"% !TeX encoding = ANSI\n",
    }
    for name, raw in cases.items():
        path = tmp_path / name
        path.write_bytes(raw)
        assert rust.detect_source_encoding(str(path)) == py.detect_source_encoding(path)


@pytest.mark.parametrize("seed", range(5))
def test_random_marker_variations_match_python(seed, tmp_path):
    import random
    rng = random.Random(seed)
    spaces = ["", " ", "\t"]
    for index in range(30):
        content = "{0}%{0}!{0}TEX{0}program{0}={0}{1}{0}\n".format(
            rng.choice(spaces), rng.choice(["pdflatex", "XeLaTeX", "lualatex.exe"]))
        assert rust.detect_latex_program(content) == py.detect_latex_program(content)


def test_unrelated_ancestor_document_is_not_a_root(tmp_path):
    project = tmp_path / "project"
    working = project / "nested" / "deep"
    working.mkdir(parents=True)
    (project / "other.tex").write_text("\\documentclass{article}\n", encoding="utf-8")
    current = working / "chapter.tex"
    current.write_text("solo testo\n", encoding="utf-8")
    assert (rust.resolve_project_root(str(current), None)
            == str(py.resolve_project_root(current)))


def test_root_falls_back_to_main_by_name(tmp_path):
    main = tmp_path / "main.tex"
    chapter = tmp_path / "chapter.tex"
    main.write_text("% solo un nome\n", encoding="utf-8")
    chapter.write_text("\\section{Chapter}\n", encoding="utf-8")
    assert (rust.resolve_project_root(str(chapter), None)
            == str(py.resolve_project_root(chapter)))


def test_nested_includes_are_relative_to_the_including_file(tmp_path):
    main = tmp_path / "main.tex"
    chapter = tmp_path / "chapters" / "chapter.tex"
    _write(main, "\\documentclass{article}\\input{chapters/chapter}\n")
    _write(chapter, "\\input{section}\n")
    _write(tmp_path / "chapters" / "section.tex", "testo\n")
    assert (rust.collect_included_files(str(main))
            == [str(path) for path in py.collect_included_files(main)])


def test_missing_root_marker_falls_through(tmp_path):
    main = tmp_path / "main.tex"
    chapter = tmp_path / "chapter.tex"
    main.write_text("\\documentclass{article}\n", encoding="utf-8")
    chapter.write_text("\\section{x}\n", encoding="utf-8")
    content = "% !TEX root = does-not-exist.tex\n"
    assert (rust.resolve_project_root(str(chapter), content)
            == str(py.resolve_project_root(chapter, content)))
