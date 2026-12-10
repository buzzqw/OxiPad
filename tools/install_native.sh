#!/usr/bin/env bash
# Installa i moduli PyO3 nell'albero core/ per l'oracolo Python.
# Uso: tools/install_native.sh [--no-build]
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

if [[ "${1:-}" != "--no-build" ]]; then
  cargo build --release --workspace --exclude oxi-desktop --exclude oxi-editor-view
fi

suffix="$(python3-config --extension-suffix 2>/dev/null || echo '.so')"
for module in \
  pq_bibtex_native pq_build_native pq_crypto_native pq_cwl_native \
  pq_encoding_native pq_latex_native pq_latex_project_native pq_regex_native \
  pq_search_native pq_syntax_native
do
  source=""
  for candidate in "target/release/lib${module}.so" "target/release/lib${module}.dylib" "target/release/${module}.dll"; do
    if [[ -f "$candidate" ]]; then source="$candidate"; break; fi
  done
  if [[ -z "$source" ]]; then
    echo "modulo nativo mancante: $module" >&2
    exit 1
  fi
  cp "$source" "core/${module}${suffix}"
  echo "installato core/${module}${suffix}"
done
