"""Session-wide test isolation.

Without an application name, QStandardPaths.AppConfigLocation resolves to
``~/.config`` itself, so tests that save build profiles (and anything else
using ``core.platform.get_config_dir``) wrote straight into the user's real
config directory. Concurrent test runs also raced on those shared files.

Point the XDG base directories at a private temporary tree *before* any Qt
object is created, so every run is hermetic.
"""

import atexit
import os
import shutil
import tempfile

_ROOT = tempfile.mkdtemp(prefix="notepadpq-tests-")
for _var, _sub in (
    ("XDG_CONFIG_HOME", "config"),
    ("XDG_DATA_HOME", "data"),
    ("XDG_CACHE_HOME", "cache"),
    ("XDG_STATE_HOME", "state"),
):
    _path = os.path.join(_ROOT, _sub)
    os.makedirs(_path, exist_ok=True)
    os.environ[_var] = _path

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
atexit.register(shutil.rmtree, _ROOT, ignore_errors=True)

# ── Fallback Python senza kernel nativi ───────────────────────────────────────
# `PQ_DISABLE_NATIVE=1` blocca l'import dei moduli di estensione prima che i
# wrapper `core/*.py` li carichino: la suite gira allora sul percorso Python.
# I test che importano direttamente il binding (differenziali) non hanno senso
# in questa modalità e vengono esclusi dalla raccolta.
_DISABLE_NATIVE = os.environ.get("PQ_DISABLE_NATIVE") == "1"

if _DISABLE_NATIVE:
    collect_ignore = [
        "test_latex_native.py",
        "test_pq_bibtex_format_native.py",
        "test_pq_bibtex_native.py",
        "test_pq_build_native.py",
        "test_pq_crypto_native.py",
        "test_pq_encoding_native.py",
        "test_pq_latex_index_native.py",
        "test_pq_latex_labels_native.py",
        "test_pq_latex_native.py",
        "test_pq_latex_parser_native.py",
        "test_pq_latex_project_native.py",
        "test_pq_latex_structure_native.py",
        "test_pq_line_ending_native.py",
        "test_pq_regex_compat.py",
        "test_pq_regex_native.py",
        "test_pq_search_native.py",
        "test_pq_syntax_go_native.py",
        "test_pq_syntax_languages_native.py",
        "test_pq_syntax_native.py",
        "test_pq_syntax_rust_native.py",
        "test_pq_syntax_style_native.py",
    ]
