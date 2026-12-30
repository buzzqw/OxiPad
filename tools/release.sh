#!/usr/bin/env bash
# Release Linux PUBBLICABILE: build SOLO in Docker (Ubuntu 22.04,
# glibc 2.35), mai la build locale. Su una distro rolling la build locale
# linka una glibc troppo nuova (qui: 2.44) e il binario non parte sulle
# macchine degli utenti. Vedi docs/RELEASE.md.
#
# Uso (dalla root del repo):
#   ./tools/release.sh [tag]     # default: v$(cat VERSION)
#   PUBKEY=<hex> ./tools/release.sh [tag]   # chiave pubblica plugin
# Output in dist/ (via tools/package-release.sh):
#   oxipad-<tag>-linux-x86_64 (+ .sha256, .sig)          binario grezzo (updater)
#   oxipad-<tag>-linux-x86_64.tar.gz (+ .sha256, .sig)   binario + documentazione
#
# Firma: usa la chiave privata Ed25519 in OXIPAD_UPDATE_SIGN_KEY oppure
# ~/.config/oxipad-release/update-ed25519.pk8; la chiave pubblica è
# incorporata dal file versionato assets/keys/update-ed25519.pub e deve
# corrispondere (gate in package-release.sh). Vedi docs/RELEASE.md.
#
# Env: OXIPAD_GLIBC_MAX (default 2.35) = tetto GLIBC verificato a fine
# build, sia dentro l'immagine sia sull'host qui sotto.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

tag="${1:-v$(cat VERSION)}"
arch=$(uname -m)
glibc_max="${OXIPAD_GLIBC_MAX:-2.35}"
bin="dist/oxipad-$tag-linux-$arch"

command -v docker >/dev/null || { echo "docker non trovato nel PATH"; exit 1; }
command -v objdump >/dev/null || { echo "objdump non trovato (pacchetto binutils): serve per il gate GLIBC"; exit 1; }

mkdir -p dist
echo "==> docker build (ubuntu:22.04 + rustup 1.97, tetto GLIBC $glibc_max)"
build_args=(-f docker/Dockerfile.release --build-arg "TAG=$tag" --build-arg "GLIBC_MAX=$glibc_max" -t oxipad-release .)
[[ -n "${PUBKEY:-}" ]] && build_args+=(--build-arg "PUBKEY=$PUBKEY")
# Hash commit per build.rs (nel container non c'è .git: vedi Dockerfile.release).
git_hash=$(git rev-parse --short=12 HEAD 2>/dev/null || true)
[[ -n "$git_hash" ]] && build_args+=(--build-arg "OXIPAD_GIT_HASH=$git_hash")
# Niente passthrough proxy di default: un proxy su 127.0.0.1 dell'host
# (es. MITM locale) è irraggiungibile dal container e rompe apt. Se la
# rete impone un proxy, aggiungerlo a mano (raggiungibile dalla rete del
# container, con la sua CA trusted):
#   build_args+=(--build-arg "HTTPS_PROXY=..." --build-arg "HTTP_PROXY=...")
nice -n 19 docker build "${build_args[@]}"

echo "==> docker run: binario in dist/"
# --user: gli output in dist/ devono restare dell'utente, non di root.
nice -n 19 docker run --rm --user "$(id -u):$(id -g)" -v "$PWD/dist:/out" oxipad-release

# Gate sull'host: il .sha256 va rigenerato da package-release.sh sul
# binario verificato (qui controlliamo che esista e sia eseguibile).
[[ -x "$bin" ]] || { echo "binario atteso assente dopo docker run: $bin"; exit 1; }
max=$(objdump -T "$bin" | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -n 1 | sed 's/^GLIBC_//')
echo "==> gate GLIBC host: $bin richiede <= $max (tetto $glibc_max)"
if [[ -z "$max" || "$(printf '%s\n%s\n' "$max" "$glibc_max" | sort -V | tail -n 1)" != "$glibc_max" ]]; then
    echo "ERRORE: $bin richiede GLIBC $max > tetto $glibc_max, NON pubblicabile" >&2
    exit 1
fi

# Gate versione: il binario deve riportare il commit reale, non il
# fallback "sconosciuto" di build.rs (succede se OXIPAD_GIT_HASH non
# arriva nel container: vedi docker/Dockerfile.release).
ver=$("$bin" --version 2>/dev/null || true)
echo "==> versione binario: $ver"
if [[ "$ver" == *sconosciuto* || -z "$ver" ]]; then
    echo "ERRORE: versione binario senza commit ($ver): NON pubblicabile" >&2
    exit 1
fi

echo "==> tarball + checksum (tools/package-release.sh)"
./tools/package-release.sh "$tag" "$bin"
