#!/usr/bin/env bash
# Pacchetto di release Linux: binario grezzo per l'updater in-app +
# tarball con eseguibile e documentazione per l'installazione manuale.
#
# Uso (dalla root del repo):
#   PROFILE=release ./install.sh          # build release (fat LTO)
#   ./tools/package-release.sh [tag]      # default: v$(cat VERSION)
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
bin="target/release/oxipad"
[[ -x "$bin" ]] || { echo "binario assente: $bin (builda prima con PROFILE=release ./install.sh)"; exit 1; }

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p dist "$stage/pkg"

raw="dist/oxipad-$tag-linux-$arch"
cp "$bin" "$raw"
chmod +x "$raw"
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
