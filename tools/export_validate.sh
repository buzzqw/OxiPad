#!/usr/bin/env bash
# Verifica esterna delle esportazioni: DOCX/ODT aperti da LibreOffice e PDF
# letto da pdftotext. Non è un test unitario: dimostra che i file sono
# realmente apribili e che la struttura (titoli, elenchi, tabelle) resta.
set -euo pipefail
cd "$(dirname "$0")/.."
profile="${PROFILE:-fast}"
dir="$(mktemp -d)"
trap 'rm -rf "$dir"' EXIT
mkdir -p "$dir/docx" "$dir/odt" "$dir/html"
cargo run --profile "$profile" -p oxi-build --example export_samples -- "$dir" >/dev/null
cargo run --profile "$profile" -p oxi-pdf --example rich_sample -- "$dir/prova.pdf" >/dev/null
if command -v libreoffice >/dev/null; then
  soffice() {
    libreoffice --headless -env:UserInstallation=file://"$dir/lo-profile" "$@" >/dev/null 2>&1
  }
  soffice --convert-to "txt:Text" --outdir "$dir/docx" "$dir/prova.docx"
  soffice --convert-to "txt:Text" --outdir "$dir/odt" "$dir/prova.odt"
  for text in "$dir/docx/prova.txt" "$dir/odt/prova.txt"; do
    for needle in "Titolo di prova" "primo" "Colonna B" "valore 2" "1. uno"; do
      grep -Fq "$needle" "$text" || {
        echo "MANCA «$needle» in $text" >&2
        exit 1
      }
    done
  done
  soffice --convert-to html --outdir "$dir/html" "$dir/prova.docx"
  grep -Fq "<h1" "$dir/html/prova.html"
  grep -Fq "<table" "$dir/html/prova.html"
  grep -Fq "<ol" "$dir/html/prova.html"
  echo "LibreOffice: DOCX/ODT apribili, titoli/elenchi/tabelle presenti"
else
  echo "LibreOffice assente: salto la verifica DOCX/ODT" >&2
fi
if command -v pdftotext >/dev/null; then
  pdftotext -layout "$dir/prova.pdf" "$dir/prova.txt"
  for needle in "Titolo di prova" "primo elemento" "Colonna A" "valore 2" "Parola finale unica XYZ"; do
    grep -Fq "$needle" "$dir/prova.txt" || {
      echo "MANCA «$needle» nel PDF" >&2
      exit 1
    }
  done
  if command -v pdfimages >/dev/null; then
    pdfimages -list "$dir/prova.pdf" | grep -q "image" || {
      echo "IMMAGINE non incorporata nel PDF" >&2
      exit 1
    }
    echo "pdfimages: immagine incorporata nel PDF"
  fi
  echo "pdftotext: PDF impaginato con titoli, elenchi, tabella e coda"
else
  echo "pdftotext assente: salto la verifica PDF" >&2
fi
