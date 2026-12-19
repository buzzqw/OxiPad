#!/usr/bin/env bash
# install.sh — installazione e build di OxiPad
#
# Ispirato a un setup.sh multi-distro: rileva la distribuzione, verifica le
# dipendenze di sistema, propone i componenti opzionali e installa
# l'applicazione. Il percorso rapido (usato anche dagli agenti) resta
# `./install.sh`: senza terminale interattivo non fa domande.
#
# Uso:
#   ./install.sh                     # build `fast`, installa in ~/.local
#   PROFILE=auto ./install.sh        # profilo scelto in base a core/RAM (vedi sotto)
#   PROFILE=release ./install.sh     # build release (LTO, ~5 min)
#   ./install.sh --deps              # installa anche le dipendenze di sistema
#   ./install.sh --all               # installa tutti i componenti opzionali
#   ./install.sh --no-optional       # nessun componente opzionale, no domande
#   ./install.sh --profile fast --prefix /usr/local
#   ./install.sh --help
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PREFIX="${PREFIX:-$HOME/.local}"
PROFILE="${PROFILE:-fast}"
BIN_DIR="$PREFIX/bin"
APPS_DIR="$PREFIX/share/applications"
METAINFO_DIR="$PREFIX/share/metainfo"
RUST_MIN="1.92"
OS="$(uname -s)"
WITH_DEPS=false
OPTIONAL_MODE="ask"   # ask | all | none

# ─── Colori e messaggi ────────────────────────────────────────────────────────

if [[ -t 1 ]]; then
    RED='\033[0;31m'; GREEN='\033[0;32m'; YELLOW='\033[1;33m'
    CYAN='\033[0;36m'; BOLD='\033[1m'; RESET='\033[0m'
else
    RED=''; GREEN=''; YELLOW=''; CYAN=''; BOLD=''; RESET=''
fi
info() { echo -e "${CYAN}ℹ ${RESET}$*"; }
ok()   { echo -e "${GREEN}✔ ${RESET}$*"; }
warn() { echo -e "${YELLOW}⚠ ${RESET}$*" >&2; }
err()  { echo -e "${RED}✘ ${RESET}$*" >&2; exit 1; }

# ─── Argomenti ────────────────────────────────────────────────────────────────

usage() {
    awk 'NR > 1 { if (/^#/) { sub(/^# ?/, ""); print } else { exit } }' "${BASH_SOURCE[0]}"
    exit 0
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        -h|--help) usage ;;
        --deps) WITH_DEPS=true ;;
        --all) OPTIONAL_MODE="all" ;;
        --no-optional) OPTIONAL_MODE="none" ;;
        --profile)
            [[ $# -ge 2 ]] || err "--profile richiede un profilo (auto, fast, release, dev)"
            PROFILE="$2"; shift ;;
        --profile=*) PROFILE="${1#*=}" ;;
        --prefix)
            [[ $# -ge 2 ]] || err "--prefix richiede una directory"
            PREFIX="$2"; shift ;;
        --prefix=*) PREFIX="${1#*=}" ;;
        *) err "opzione sconosciuta: $1 (usa --help)" ;;
    esac
    shift
done

case "$PROFILE" in
    fast|release|dev|auto) ;;
    *) err "profilo non valido: $PROFILE (auto, fast, release, dev)" ;;
esac
# Profilo effettivo della build: per `auto` lo sceglie apply_auto_profile.
TARGET_PROFILE="$PROFILE"
AUTO_DESC=""

BIN_DIR="$PREFIX/bin"
APPS_DIR="$PREFIX/share/applications"
METAINFO_DIR="$PREFIX/share/metainfo"

# ─── Rilevamento distribuzione ────────────────────────────────────────────────

detect_distro() {
    case "$OS" in
        Darwin) echo "macos"; return ;;
        Linux) ;;
        *) echo "other"; return ;;
    esac
    if command -v pacman &>/dev/null; then echo "arch"
    elif command -v apt-get &>/dev/null; then echo "debian"
    elif command -v dnf &>/dev/null; then echo "fedora"
    elif command -v zypper &>/dev/null; then echo "suse"
    else echo "linux"
    fi
}
DISTRO="$(detect_distro)"

# ─── Helper: privilegi e installazione pacchetti ──────────────────────────────

run_privileged() {
    if [[ $EUID -eq 0 ]]; then
        "$@"
    elif command -v sudo &>/dev/null; then
        sudo "$@"
    else
        err "servono i privilegi di root (sudo non disponibile)"
    fi
}

APT_UPDATED=false
pm_install() {
    local pkgs=("$@")
    [[ ${#pkgs[@]} -eq 0 ]] && return 0
    info "Installazione: ${pkgs[*]}"
    case "$DISTRO" in
        debian)
            if ! $APT_UPDATED; then
                run_privileged apt-get update -qq || true
                APT_UPDATED=true
            fi
            run_privileged apt-get install -y --no-install-recommends "${pkgs[@]}"
            ;;
        fedora) run_privileged dnf install -y "${pkgs[@]}" ;;
        arch)   run_privileged pacman -S --needed --noconfirm "${pkgs[@]}" ;;
        suse)   run_privileged zypper install -y "${pkgs[@]}" ;;
        macos)  brew install "${pkgs[@]}" ;;
        *)      warn "distribuzione non riconosciuta: installa a mano ${pkgs[*]}"; return 1 ;;
    esac
}

# Installa un pacchetto alla volta: un nome assente non blocca gli altri.
pm_install_each() {
    local pkg failed=0
    for pkg in "$@"; do
        pm_install "$pkg" || { warn "pacchetto non disponibile: $pkg"; failed=1; }
    done
    return $failed
}

# ─── Dipendenze di sistema ────────────────────────────────────────────────────

system_packages() {
    case "$DISTRO" in
        debian)
            echo "build-essential pkg-config libxkbcommon0 libxkbcommon-x11-0 \
libxcb-cursor0 libxcb-icccm4 libxcb-image0 libxcb-keysyms1 libxcb-randr0 \
libxcb-render-util0 libxcb-shape0 libxcb-xfixes0 libxcb-xkb1 libfontconfig1 \
libfreetype6 libegl1 libgl1 libdbus-1-3 libxcomposite1 libxdamage1 \
libxrandr2 libasound2 libxtst6 libxi6 xdg-utils libglib2.0-bin" ;;
        arch)
            echo "base-devel pkgconf libxkbcommon libxkbcommon-x11 libxcb \
libxcb-util libfontconfig freetype2 libglvnd libxi libxtst libxcursor \
libxrandr libxinerama libxcomposite libxdamage alsa-lib dbus xdg-utils glib2" ;;
        fedora)
            echo "gcc gcc-c++ make pkgconf-pkg-config libxkbcommon libxkbcommon-x11 \
libxcb libxcb-util fontconfig freetype libglvnd libXi libXtst libXcursor \
libXrandr libXinerama libXcomposite libXdamage alsa-lib dbus-libs xdg-utils glib2" ;;
        suse)
            echo "gcc gcc-c++ make pkg-config libxkbcommon0 libxkbcommon-x11-0 \
libxcb-cursor0 libxcb-icccm4 libxcb-image0 libxcb-keysyms1 libxcb-randr0 \
libxcb-render-util0 libxcb-shape0 libxcb-xfixes0 libxcb-xkb1 fontconfig \
freetype2 libEGL1 libGL1 libdbus-1-3 libXcomposite1 libXdamage1 libXrandr2 \
alsa libXtst6 libXi6 xdg-utils glib2-tools" ;;
        macos)
            echo "pkg-config" ;;
        *) echo "" ;;
    esac
}

# libasound2 è diventato libasound2t64 su Ubuntu 24.04: riprova con il nuovo nome.
install_system_packages() {
    local pkgs
    read -r -a pkgs <<< "$(system_packages)"
    [[ ${#pkgs[@]} -eq 0 ]] && { warn "nessuna lista pacchetti per $OS"; return 0; }
    if [[ "$DISTRO" == "debian" ]]; then
        if ! pm_install "${pkgs[@]}"; then
            local alt=() p
            for p in "${pkgs[@]}"; do
                [[ "$p" == "libasound2" ]] && p="libasound2t64"
                alt+=("$p")
            done
            pm_install "${alt[@]}" || warn "alcune dipendenze non sono state installate"
        fi
    else
        pm_install "${pkgs[@]}" || warn "alcune dipendenze non sono state installate"
    fi
}

deps_ok() {
    [[ "$DISTRO" == "other" || "$DISTRO" == "linux" ]] && return 0
    command -v pkg-config &>/dev/null || command -v pkgconf &>/dev/null || return 1
    if [[ "$DISTRO" == "macos" ]]; then return 0; fi
    if command -v ldconfig &>/dev/null; then
        # grep senza -q: con pipefail, grep -q chiude la pipe in anticipo e
        # ldconfig muore di SIGPIPE (141), falsando il controllo.
        ldconfig -p 2>/dev/null | grep "libxkbcommon\.so" >/dev/null || return 1
    fi
    return 0
}

# ─── Toolchain Rust ───────────────────────────────────────────────────────────

version_ge() { [[ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | tail -n1)" == "$1" ]]; }

check_rust() {
    if ! command -v cargo &>/dev/null || ! command -v rustc &>/dev/null; then
        err "Rust non trovato. Installa rustup da https://rustup.rs (serve Rust >= $RUST_MIN)."
    fi
    local have
    have="$(rustc --version | awk '{print $2}')"
    if version_ge "$have" "$RUST_MIN"; then
        ok "Rust $have (>= $RUST_MIN)"
    else
        warn "Rust $have è più vecchio di $RUST_MIN: aggiorna con 'rustup update stable'."
        [[ "$TARGET_PROFILE" == "release" ]] && err "build release bloccata: toolchain troppo vecchia."
    fi
}

# ─── Componenti opzionali ─────────────────────────────────────────────────────

# Comandi che dimostrano che un gruppo è presente.
group_commands() {
    case "$1" in
        latex)    echo "latexmk pdflatex" ;;
        pandoc)   echo "pandoc" ;;
        lsp)      echo "texlab clangd pylsp" ;;
        git)      echo "git" ;;
        hunspell) echo "hunspell" ;;
        print)    echo "lp" ;;
        typst)    echo "typst" ;;
        rust)     echo "" ;;
        *)        echo "" ;;
    esac
}

group_state() {
    local cmds c total=0 found=0
    cmds="$(group_commands "$1")"
    if [[ -z "$cmds" ]]; then
        if [[ "$1" == "rust" ]] && command -v rustup &>/dev/null \
            && rustup component list --installed 2>/dev/null | grep rustfmt >/dev/null; then
            echo "all"
        else
            echo "none"
        fi
        return
    fi
    for c in $cmds; do
        total=$((total + 1))
        command -v "$c" &>/dev/null && found=$((found + 1))
    done
    if [[ $found -eq $total ]]; then echo "all"
    elif [[ $found -gt 0 ]]; then echo "partial"
    else echo "none"
    fi
}

state_label() {
    case "$1" in
        all) echo "✓ presente" ;;
        partial) echo "~ parziale" ;;
        *) echo "✗ assente" ;;
    esac
}

# Pacchetti per gruppo e distribuzione (una voce per riga, spazi separati).
group_packages() {
    case "$1:$DISTRO" in
        latex:debian) echo "texlive-latex-base texlive-latex-recommended texlive-latex-extra latexmk chktex texlive-binaries" ;;
        latex:arch)   echo "texlive-basic texlive-latex texlive-latexextra latexmk chktex texlive-bin" ;;
        latex:fedora) echo "texlive-scheme-basic texlive-latex latexmk chktex" ;;
        latex:suse)   echo "texlive-latex texlive-latexmk chktex" ;;
        latex:macos)  echo "" ;;
        pandoc:*)     echo "pandoc" ;;
        lsp:debian)   echo "texlab clangd python3-pylsp" ;;
        lsp:arch)     echo "texlab clang python-lsp-server" ;;
        lsp:fedora)   echo "texlab clang-tools-extra python3-pylsp" ;;
        lsp:suse)     echo "texlab clang-tools python3-pylsp" ;;
        lsp:macos)    echo "texlab llvm python-lsp-server" ;;
        git:*)        echo "git" ;;
        hunspell:debian) echo "hunspell hunspell-en-us hunspell-it" ;;
        hunspell:arch)   echo "hunspell hunspell-en_us hunspell-it" ;;
        hunspell:fedora) echo "hunspell hunspell-en hunspell-it" ;;
        hunspell:suse)   echo "hunspell hunspell-en hunspell-it" ;;
        hunspell:macos)  echo "hunspell" ;;
        print:debian) echo "cups-client" ;;
        print:arch)   echo "cups" ;;
        print:fedora) echo "cups-client" ;;
        print:suse)   echo "cups-client" ;;
        print:macos)  echo "" ;;
        typst:arch)   echo "typst" ;;
        typst:fedora) echo "typst" ;;
        typst:debian) echo "typst" ;;
        typst:suse)   echo "" ;;
        typst:macos)  echo "typst" ;;
        *) echo "" ;;
    esac
}

install_group() {
    local group="$1" pkgs
    if [[ "$group" == "rust" ]]; then
        if command -v rustup &>/dev/null; then
            rustup component add rustfmt clippy && ok "rustfmt e clippy installati"
        else
            warn "rustup non presente: installa rustfmt/clippy con il tuo gestore di Rust"
        fi
        return
    fi
    pkgs="$(group_packages "$group")"
    if [[ -z "$pkgs" ]]; then
        warn "gruppo '$group' non disponibile per $DISTRO: salta"
        return
    fi
    read -r -a pkgs <<< "$pkgs"
    pm_install_each "${pkgs[@]}" || true
    if [[ "$group" == "typst" ]] && ! command -v typst &>/dev/null && command -v cargo &>/dev/null; then
        info "typst non pacchettizzato: provo 'cargo install typst-cli'"
        cargo install --locked typst-cli || warn "installazione di typst fallita"
    fi
}

choose_optional() {
    local groups=(latex pandoc lsp git hunspell print typst rust)
    local labels=(
        "LaTeX completo (latexmk, pdflatex, chktex, synctex)"
        "Pandoc (export DOCX/ODT/HTML)"
        "LSP (texlab, clangd, pylsp)"
        "Git (pannello Git)"
        "Correttore ortografico (hunspell)"
        "Stampa (cups: lp, lpstat)"
        "Typst (anteprima e compilazione)"
        "Componenti Rust (rustfmt, clippy)"
    )
    local i choice state selected=()

    echo
    echo "╔══════════════════════════════════════════════════════════════════╗"
    echo "║  Componenti opzionali — OxiPad                                  ║"
    echo "╠══════════════════════════════════════════════════════════════════╣"
    for i in "${!groups[@]}"; do
        state="$(group_state "${groups[$i]}")"
        printf "║  [%d] %-46s %14s ║\n" "$((i + 1))" "${labels[$i]}" "$(state_label "$state")"
    done
    echo "║  [a] Tutti                                                       ║"
    echo "║  [n] Nessuno (solo applicazione)                                 ║"
    echo "╚══════════════════════════════════════════════════════════════════╝"
    read -r -p "Scelta (es. 1 2 3, a, n) [n]: " choice || true
    choice="${choice:-n}"

    case "$choice" in
        a|A) selected=("${groups[@]}") ;;
        n|N) return 0 ;;
        *)
            for i in "${!groups[@]}"; do
                [[ " $choice " == *" $((i + 1)) "* ]] && selected+=("${groups[$i]}")
            done
            # forma compatta: "123"
            if [[ ${#selected[@]} -eq 0 && "$choice" =~ ^[0-9]+$ ]]; then
                for i in "${!groups[@]}"; do
                    [[ "$choice" == *"$((i + 1))"* ]] && selected+=("${groups[$i]}")
                done
            fi
            ;;
    esac

    if [[ ${#selected[@]} -eq 0 ]]; then
        info "Nessun componente opzionale selezionato."
        return 0
    fi
    for group in "${selected[@]}"; do
        install_group "$group"
    done
}

# ─── Profilo automatico ───────────────────────────────────────────────────────
# Cargo non ha profili condizionali: il manifest è statico. L'«auto» sta
# nello script: rileva core e RAM disponibili e imposta il profilo
# effettivo tramite le variabili d'ambiente di configurazione Cargo
# (CARGO_PROFILE_<PROFILO>_<CHIAVE> e CARGO_BUILD_JOBS), che vincono sul
# manifest senza modificarlo. Override per ambienti limitati (cgroup,
# container, CI): OXIPAD_AUTO_JOBS, OXIPAD_AUTO_MEM_GB.
# OXIPAD_AUTO_DRY_RUN=1 stampa la scelta ed esce senza buildare.

auto_jobs() {
    if [[ -n "${OXIPAD_AUTO_JOBS:-}" ]]; then echo "$OXIPAD_AUTO_JOBS"; return; fi
    if command -v nproc &>/dev/null; then nproc;
    elif [[ $OS == macos ]] && command -v sysctl &>/dev/null; then sysctl -n hw.ncpu;
    else echo 1; fi
}

auto_mem_gb() {  # 0 = non rilevabile
    if [[ -n "${OXIPAD_AUTO_MEM_GB:-}" ]]; then echo "$OXIPAD_AUTO_MEM_GB"; return; fi
    if [[ -r /proc/meminfo ]]; then
        awk '/^MemAvailable:/ { print int($2 / 1048576) }' /proc/meminfo
    elif [[ $OS == macos ]] && command -v sysctl &>/dev/null; then
        local bytes; bytes="$(sysctl -n hw.memsize 2>/dev/null || echo 0)"
        echo $(( bytes / 1073741824 ))
    else echo 0; fi
}

apply_auto_profile() {
    local jobs mem cap_by_mem units
    jobs="$(auto_jobs)"; mem="$(auto_mem_gb)"
    # ~2 GiB per rustc concorrente/unità di codegen: oltre, il guadagno di
    # parallelismo non vale il rischio di OOM sui processi più grandi
    # (oxi-desktop in LTO è il caso critico).
    if [[ $mem -gt 0 ]]; then
        cap_by_mem=$(( mem / 2 )); (( cap_by_mem < 1 )) && cap_by_mem=1
        (( jobs > cap_by_mem )) && jobs=$cap_by_mem
    fi
    units=$(( jobs < 16 ? jobs : 16 ))
    if [[ $jobs -ge 4 ]]; then
        # Abbastanza CPU da pagare una LTO: thin (non fat) per restare
        # parallela, codegen-units commisurate alla macchina.
        TARGET_PROFILE="release"
        export CARGO_PROFILE_RELEASE_LTO="thin"
        export CARGO_PROFILE_RELEASE_CODEGEN_UNITS="$units"
        AUTO_DESC="release, LTO thin, codegen-units=$units"
    else
        # Pochi core: niente LTO, build rapida e leggera (profilo fast,
        # ma con unità ridotte invece delle 16 fisse del manifest).
        TARGET_PROFILE="fast"
        export CARGO_PROFILE_FAST_CODEGEN_UNITS="$units"
        AUTO_DESC="fast (niente LTO), codegen-units=$units"
    fi
    export CARGO_BUILD_JOBS="$jobs"
    info "Profilo auto: $AUTO_DESC, jobs=$jobs, RAM rilevata ${mem} GiB (0 = non rilevata)."
}

# ─── Build e installazione ────────────────────────────────────────────────────

build_and_install() {
    cd "$ROOT"
    info "Build OxiPad (profilo $TARGET_PROFILE${AUTO_DESC:+, $AUTO_DESC})..."
    cargo build --profile "$TARGET_PROFILE" -p oxi-desktop

    install -Dm755 "$ROOT/target/$TARGET_PROFILE/oxipad" "$BIN_DIR/oxipad"
    # L'ultima build locale resta anche nel repository (ignorata da git),
    # pronta da copiare o lanciare senza cercarla in target/.
    install -Dm755 "$ROOT/target/$TARGET_PROFILE/oxipad" "$ROOT/oxipad"
    # Exec assoluto nel .desktop installato: il PATH della sessione grafica
    # spesso non include ~/.local/bin e i menu (Gio, Garcon/Whisker) nascondono
    # le voci il cui eseguibile non è risolvibile nel PATH. Il file in assets/
    # resta relativo, per i pacchetti di distribuzione (installano in /usr/bin).
    local bin_exec="$BIN_DIR/oxipad"
    [[ "$bin_exec" == *[[:space:]]* ]] && bin_exec="\"${bin_exec//\"/\\\"}\""
    BIN_EXEC="$bin_exec" awk '
        /^Exec=oxipad / { print "Exec=" ENVIRON["BIN_EXEC"] " " substr($0, index($0, " ") + 1); next }
        { print }
    ' "$ROOT/assets/desktop/oxipad.desktop" \
        | install -Dm644 /dev/stdin "$APPS_DIR/oxipad.desktop"
    local size
    for size in 16 32 48 64 128 256; do
        install -Dm644 "$ROOT/assets/icons/oxipad_${size}.png" \
            "$PREFIX/share/icons/hicolor/${size}x${size}/apps/oxipad.png"
    done
    install -Dm644 "$ROOT/assets/icons/oxipad.svg" \
        "$PREFIX/share/icons/hicolor/scalable/apps/oxipad.svg"
    install -Dm644 "$ROOT/assets/desktop/io.github.buzzqw.OxiPad.metainfo.xml" \
        "$METAINFO_DIR/io.github.buzzqw.OxiPad.metainfo.xml"

    if command -v update-desktop-database &>/dev/null; then
        update-desktop-database "$APPS_DIR" &>/dev/null || true
    fi
    if command -v gtk-update-icon-cache &>/dev/null; then
        gtk-update-icon-cache -q -t -f "$PREFIX/share/icons/hicolor" &>/dev/null || true
    fi
    ok "Installato in $BIN_DIR/oxipad"
    ok "Ultima build copiata in $ROOT/oxipad"
}

verify_install() {
    echo
    echo "── Verifica ──────────────────────────────────────────────────────"
    local version
    if version="$("$BIN_DIR/oxipad" --version 2>/dev/null)"; then
        ok "$version"
    else
        warn "il binario installato non risponde a --version"
    fi
    printf "   %-22s %s\n" "Build locale:" "$ROOT/oxipad"
    local tool
    for tool in latexmk pdflatex pandoc texlab clangd pylsp git hunspell typst; do
        if command -v "$tool" &>/dev/null; then
            printf "   %-22s OK\n" "$tool"
        else
            printf "   %-22s non installato\n" "$tool"
        fi
    done
    if command -v rustup &>/dev/null; then
        rustup component list --installed 2>/dev/null | grep rustfmt >/dev/null \
            && printf "   %-22s OK\n" "rustfmt" \
            || printf "   %-22s non installato\n" "rustfmt"
    fi
}

# ─── Main ─────────────────────────────────────────────────────────────────────

echo -e "${BOLD}=== OxiPad setup ===${RESET} ($OS/$DISTRO, profilo $PROFILE)"
echo

if [[ $PROFILE == auto ]]; then
    apply_auto_profile
    if [[ -n "${OXIPAD_AUTO_DRY_RUN:-}" ]]; then
        info "Dry-run: nessuna build. Profilo effettivo: $TARGET_PROFILE ($AUTO_DESC)."
        exit 0
    fi
fi

check_rust

if $WITH_DEPS; then
    install_system_packages
elif ! deps_ok; then
    warn "mancano alcune librerie di sistema (X11/Wayland, fontconfig)."
    warn "Rilancia con: ./install.sh --deps"
fi

case "$OPTIONAL_MODE" in
    all)  for g in latex pandoc lsp git hunspell print typst rust; do install_group "$g"; done ;;
    none) : ;;
    ask)
        if [[ -t 0 ]]; then
            choose_optional
        else
            info "Nessun terminale interattivo: salto i componenti opzionali (usa --all)."
        fi
        ;;
esac

build_and_install
verify_install

echo
echo -e "${GREEN}${BOLD}=== OxiPad installato ===${RESET}"
echo "Avvia con: $BIN_DIR/oxipad"
echo "Oppure dal menu applicazioni (Linux)."
