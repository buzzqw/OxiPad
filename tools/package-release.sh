#!/usr/bin/env bash
# Pacchetto di release Linux: binario grezzo per l'updater in-app +
# tarball con eseguibile e documentazione per l'installazione manuale.
#
# Uso (dalla root del repo):
#   ./tools/release.sh [tag]              # SOLO build Docker (glibc 2.35): percorso release
#   ./tools/package-release.sh [tag] [binario]
#                                         # default: v$(cat VERSION), target/release/oxipad
# Il secondo argomento è il sorgente del binario (release.sh passa quello
# buildato in Docker). Senza, si usa la build locale: su distri rolling il
# gate GLIBC qui sotto blocca la pubblicazione, come deve essere.
# Output in dist/:
#   oxipad-<tag>-linux-<arch>                 binario grezzo (updater)
#   oxipad-<tag>-linux-<arch>.sha256          checksum del binario
#   oxipad-<tag>-linux-<arch>.tar.gz          binario + README/LICENSE/NOTICE/manuali
#   oxipad-<tag>-linux-<arch>.tar.gz.sha256   checksum del tarball
#
# Niente AppImage: il binario Rust è autonomo a sufficienza per girare
# su qualsiasi Linux x86_64; il tarball copre documentazione e checksum.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

tag="${1:-v$(cat VERSION)}"
arch=$(uname -m)
bin="${2:-target/release/oxipad}"
glibc_max="${OXIPAD_GLIBC_MAX:-2.35}"
[[ -x "$bin" ]] || { echo "binario assente: $bin (per le release usa ./tools/release.sh)"; exit 1; }

# Gate GLIBC: un binario buildato su distro rolling richiede glibc troppo
# nuove per gli utenti. Tetto default 2.35 (Ubuntu 22.04).
if command -v objdump >/dev/null; then
    max=$(objdump -T "$bin" | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -n 1 | sed 's/^GLIBC_//')
    if [[ -z "$max" || "$(printf '%s\n%s\n' "$max" "$glibc_max" | sort -V | tail -n 1)" != "$glibc_max" ]]; then
        echo "ERRORE: $bin richiede GLIBC $max (tetto $glibc_max): non pubblicabile." >&2
        echo "Usa ./tools/release.sh (build Docker ubuntu:22.04)." >&2
        exit 1
    fi
    echo "gate GLIBC ok: $bin richiede <= $max (tetto $glibc_max)"
else
    echo "ATTENZIONE: objdump assente, gate GLIBC saltato" >&2
fi

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p dist "$stage/pkg"

raw="dist/oxipad-$tag-linux-$arch"
# release.sh passa come sorgente lo stesso path già in dist/: niente cp.
[[ "$bin" != "$raw" ]] && cp "$bin" "$raw"
# Il binario da Docker arriva di root ma già 0755: chmod solo se serve.
[[ -x "$raw" ]] || chmod +x "$raw"
(cd dist && sha256sum "$(basename "$raw")" > "$(basename "$raw").sha256")

install -m755 "$bin" "$stage/pkg/oxipad"
install -m644 README.md LICENSE NOTICE "$stage/pkg/"
mkdir -p "$stage/pkg/docs/manuali"
install -m644 docs/manuali/*.md "$stage/pkg/docs/manuali/" 2>/dev/null || true
install -m644 docs/plugin-format.md "$stage/pkg/docs/" 2>/dev/null || true
tar -czf "dist/oxipad-$tag-linux-$arch.tar.gz" -C "$stage/pkg" .
(cd dist && sha256sum "$(basename "$raw").tar.gz" > "$(basename "$raw").tar.gz.sha256")

echo "pacchetti in dist/:"
ls -l dist/
