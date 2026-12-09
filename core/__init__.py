# NotePadPQ package
"""NotePadPQ core.

`PQ_DISABLE_NATIVE=1` disabilita i moduli di estensione PyO3 e C++ e lascia
attivi solo i fallback Python.  Serve per test/diagnosi e per verificare che
l'applicazione resti utilizzabile senza toolchain nativa.
"""

from __future__ import annotations

import os
import sys

_NATIVE_MODULES = {
    "pq_bibtex_native", "pq_build_native", "pq_crypto_native", "pq_cwl_native",
    "pq_encoding_native", "pq_latex_native", "pq_latex_project_native",
    "pq_regex_native", "pq_search_native", "pq_syntax_native",
    "_latex_native", "_code_native",
}


class _BlockNativeExtensions:
    def find_spec(self, fullname, path=None, target=None):
        if fullname.rsplit(".", 1)[-1] in _NATIVE_MODULES:
            raise ImportError(
                f"native extensions disabled by PQ_DISABLE_NATIVE: {fullname}")
        return None


if os.environ.get("PQ_DISABLE_NATIVE") == "1" and not any(
        getattr(finder, "__name__", "") == _BlockNativeExtensions.__name__
        for finder in sys.meta_path):
    sys.meta_path.insert(0, _BlockNativeExtensions())
