#!/usr/bin/env bash
# versiona.sh — Release automation for OxiPad.
#
# Inspired by NotePadPQ's universal versiona.sh (auto-detection,
# release-notes generation with optional Claude AI, interactive
# preview/edit) and oxterm's leaner flow (explicit version argument,
# --dry-run without prompts, clean-tree and gh-auth prechecks,
# opt-in MITM proxy, local install at the end).
#
# OxiPad specifics:
#   * The single source of truth is the plain `VERSION` file
#     (crates keep a fixed version; see tools/bump_version.py).
#   * Scheme 1.0.xxx: the patch grows by 1 at every commit (git hook)
#     and at every release, with no rollover to minor/major.
#   * The release commit subject is "chore: release X.Y.Z"; it is made
#     with OXIPAD_SKIP_VERSION_BUMP=1 so the hook does not bump again.
#   * After publishing, ./install.sh refreshes ~/.local/bin/oxipad
#     (skip with --no-install).
#
# Usage:
#   ./versiona.sh --dry-run     # show version + notes, change nothing
#   ./versiona.sh               # bump the patch component
#   ./versiona.sh 1.2.0         # release an explicit version
#   ./versiona.sh --no-install  # release without updating the local binary
#
# Optional: ANTHROPIC_API_KEY for AI release notes, and a local
# .versiona.conf can set RELEASE_LANG, MAIN_BRANCH and
# EXTRA_UPDATE_FILES=( "path" ... ). The MITM proxy is only probed
# when OXIPAD_USE_MITM_PROXY=1 (MITM_CA_FILE overrides the CA path).

set -euo pipefail

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
CYAN='\033[0;36m'
BOLD='\033[1m'
RESET='\033[0m'

info() { printf '%b\n' "${CYAN}i${RESET} $*"; }
ok() { printf '%b\n' "${GREEN}OK${RESET} $*"; }
warn() { printf '%b\n' "${YELLOW}Warning:${RESET} $*" >&2; }
err() { printf '%b\n' "${RED}Error:${RESET} $*" >&2; exit 1; }
sep() { printf '%b\n' "${BOLD}──────────────────────────────────────────────${RESET}"; }

DRY_RUN=false
SKIP_INSTALL=false
REQUESTED_VERSION=""
for arg in "$@"; do
    case "$arg" in
        --dry-run) DRY_RUN=true ;;
        --no-install) SKIP_INSTALL=true ;;
        -h|--help)
            sed -n '2,30p' "$0"
            exit 0
            ;;
        v*) REQUESTED_VERSION="${arg#v}" ;;
        *) REQUESTED_VERSION="$arg" ;;
    esac
done

git rev-parse --git-dir >/dev/null 2>&1 || err "Run this script inside a git repository."
REPO_ROOT="$(git rev-parse --show-toplevel)"
cd "$REPO_ROOT"

configure_external_proxy() {
    # Routing git/gh/curl through a local MITM proxy with a custom CA
    # is opt-in only: without OXIPAD_USE_MITM_PROXY=1, probe nothing.
    if [[ "${OXIPAD_USE_MITM_PROXY:-}" != "1" ]]; then
        return 0
    fi
    if (exec 3<>/dev/tcp/127.0.0.1/8088) 2>/dev/null; then
        exec 3>&-
        exec 3<&-
        local proxy="http://127.0.0.1:8088"
        local mitm_ca="${MITM_CA_FILE:-${HOME}/.mitmproxy/mitmproxy-ca-cert.pem}"
        export http_proxy="$proxy"
        export https_proxy="$proxy"
        export HTTP_PROXY="$proxy"
        export HTTPS_PROXY="$proxy"
        if [[ -f "$mitm_ca" ]]; then
            export SSL_CERT_FILE="$mitm_ca"
            export CURL_CA_BUNDLE="$mitm_ca"
            export GIT_SSL_CAINFO="$mitm_ca"
            info "Using local MITM CA at ${mitm_ca}."
        fi
        info "Using local MITM proxy at ${proxy}."
    fi
}

configure_external_proxy

# Local overrides: RELEASE_LANG, MAIN_BRANCH, EXTRA_UPDATE_FILES=(...).
RELEASE_LANG=""
MAIN_BRANCH=""
EXTRA_UPDATE_FILES=()
if [[ -f ".versiona.conf" ]]; then
    # shellcheck disable=SC1091
    source ".versiona.conf"
fi

detect_project_name() {
    local remote_url
    remote_url=$(git remote get-url origin 2>/dev/null || true)
    if [[ -n "$remote_url" ]]; then
        basename "$remote_url" .git
        return
    fi
    basename "$(pwd)"
}
PROJECT_NAME=$(detect_project_name)

detect_main_branch() {
    if [[ -n "$MAIN_BRANCH" ]]; then
        echo "$MAIN_BRANCH"
        return
    fi
    local ref
    ref=$(git symbolic-ref refs/remotes/origin/HEAD 2>/dev/null | sed 's|.*/||' || true)
    if [[ -n "$ref" ]]; then
        echo "$ref"
        return
    fi
    for b in main master develop; do
        if git show-ref --verify --quiet "refs/heads/$b"; then
            echo "$b"
            return
        fi
    done
    git rev-parse --abbrev-ref HEAD
}
MAIN_BRANCH=$(detect_main_branch)

detect_platform() {
    local url
    url=$(git remote get-url origin 2>/dev/null || true)
    if [[ "$url" == *"github.com"* ]]; then echo "github"
    elif [[ "$url" == *"gitlab"* ]]; then echo "gitlab"
    else echo "none"
    fi
}
PLATFORM=$(detect_platform)

detect_language() {
    if [[ -n "$RELEASE_LANG" ]]; then
        echo "$RELEASE_LANG"
        return
    fi
    if grep -q "Italiano\|Funzionalità\|Installazione" README.md 2>/dev/null; then
        echo "it"
        return
    fi
    echo "en"
}
LANG_NOTES=$(detect_language)

if [[ "$DRY_RUN" == false ]]; then
    [[ -n "$(git status --porcelain)" ]] || true
    if [[ -n "$(git status --porcelain)" ]]; then
        err "The working tree must be clean before creating a release."
    fi
    if [[ "$PLATFORM" == "github" ]]; then
        command -v gh >/dev/null 2>&1 || err "GitHub CLI (gh) is required to publish the release."
        gh auth status >/dev/null 2>&1 || \
            err "GitHub CLI is not authenticated. Run 'gh auth login' first."
    fi
fi

# ── Version: the plain VERSION file is the only source of truth ────────────
[[ -f VERSION ]] || err "VERSION file not found; OxiPad keeps its version there."
CURRENT_VERSION="$(tr -d '[:space:]' < VERSION)"
[[ "$CURRENT_VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+([.-][0-9A-Za-z][0-9A-Za-z.-]*)?$ ]] || \
    err "Could not read a valid version from VERSION ('${CURRENT_VERSION}')."

if [[ -n "$REQUESTED_VERSION" ]]; then
    VERSION="$REQUESTED_VERSION"
else
    IFS='.' read -r MAJOR MINOR PATCH <<< "${CURRENT_VERSION%%[-+]*}"
    # OxiPad scheme: 1.0.xxx, patch +1 with no rollover (see bump_version.py).
    PATCH=$(( ${PATCH:-0} + 1 ))
    VERSION="${MAJOR}.${MINOR}.${PATCH}"
fi
[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+([.-][0-9A-Za-z][0-9A-Za-z.-]*)?$ ]] || \
    err "Invalid version '${VERSION}'. Use X.Y.Z (e.g. ${CURRENT_VERSION})."
TAG_VERSION="v${VERSION}"
if git rev-parse -q --verify "refs/tags/${TAG_VERSION}" >/dev/null; then
    err "Tag ${TAG_VERSION} already exists: choose another version or delete the tag first."
fi

# ── Release notes from commits since the last tag ───────────────────────────
LATEST_TAG="$(git describe --tags --abbrev=0 --match 'v[0-9]*' 2>/dev/null || true)"
if [[ -n "$LATEST_TAG" ]]; then
    RAW_COMMITS="$(git log "${LATEST_TAG}..HEAD" --pretty=tformat:'---commit---%n%B' --no-merges || true)"
else
    RAW_COMMITS="$(git log --pretty=tformat:'---commit---%n%B' --no-merges || true)"
fi
FILTERED_COMMITS="$(printf '%s\n' "$RAW_COMMITS" | grep -Eiv '^chore: (release|bump|version) ' || true)"

generate_release_notes() {
    local commits="$1" version="$2" lang="$3"
    local prompt
    if [[ "$lang" == "it" ]]; then
        prompt="Trasforma i seguenti commit message git in note di rilascio professionali per ${PROJECT_NAME} v${version}.

Istruzioni:
- Scrivi in italiano
- Raggruppa per categoria con questi titoli (includi solo quelle presenti):
  ## 🆕 Nuove funzionalità
  ## ⚡ Miglioramenti
  ## 🐛 Correzioni di bug
  ## 🔧 Manutenzione
- Ogni voce come elenco puntato con •
- Linguaggio chiaro, orientato all'utente finale
- Ometti commit di tipo 'chore: release', 'chore: bump', 'chore: version'
- Massimo 2 righe per voce, inizia direttamente con le categorie

Commit:
${commits}"
    else
        prompt="Transform the following git commit messages into professional release notes for ${PROJECT_NAME} v${version}.

Instructions:
- Write in English
- Group by category using these headings (include only those present):
  ## 🆕 New Features
  ## ⚡ Improvements
  ## 🐛 Bug Fixes
  ## 🔧 Maintenance
- Each entry as a bullet point with •
- Clear language aimed at end users
- Omit commits of type 'chore: release', 'chore: bump', 'chore: version'
- Maximum 2 lines per entry, start directly with the categories

Commit:
${commits}"
    fi

    if command -v curl &>/dev/null && command -v jq &>/dev/null && [[ -n "${ANTHROPIC_API_KEY:-}" ]]; then
        info "Generating notes with Claude AI..." >&2
        local payload result
        payload=$(jq -n --arg txt "$prompt" '{
            model: "claude-haiku-4-5-20251001",
            max_tokens: 2048,
            messages: [{"role": "user", "content": $txt}]
        }')
        result=$(curl -sf --max-time 30 -X POST "https://api.anthropic.com/v1/messages" \
            -H "x-api-key: $ANTHROPIC_API_KEY" \
            -H "anthropic-version: 2023-06-01" \
            -H "content-type: application/json" \
            -d "$payload" | jq -r '.content[0].text' 2>/dev/null || true)
        if [[ -n "$result" && "$result" != "null" ]]; then
            ok "Notes generated with AI." >&2
            echo "$result"
            return 0
        fi
        warn "Claude API unreachable or key invalid; using the basic grouping."
    else
        warn "AI unavailable (curl/jq missing or ANTHROPIC_API_KEY unset); using the basic grouping." >&2
    fi

    local feat="" fix="" perf="" other=""
    while IFS= read -r subj; do
        local clean
        clean=$(printf '%s' "$subj" | sed -E 's/^[a-z]+(\([^)]+\))?: //')
        if [[ "$subj" =~ ^feat ]]; then feat+="• $clean"$'\n'
        elif [[ "$subj" =~ ^fix ]]; then fix+="• $clean"$'\n'
        elif [[ "$subj" =~ ^perf ]]; then perf+="• $clean"$'\n'
        else other+="• $clean"$'\n'
        fi
    done < <(
        printf '%s\n' "$commits" \
            | awk '/^---commit---/ { if (s != "") print s; s = ""; next }
                   /^[[:space:]]*$/ { next }
                   s == ""          { s = $0 }
                   END              { if (s != "") print s }' \
            | grep -Eiv "^chore: (release|bump|version)" || true
    )

    local out=""
    if [[ "$lang" == "it" ]]; then
        [[ -n "$feat" ]] && out+=$'## 🆕 Nuove funzionalità\n'"$feat"$'\n'
        [[ -n "$perf" ]] && out+=$'## ⚡ Miglioramenti\n'"$perf"$'\n'
        [[ -n "$fix" ]] && out+=$'## 🐛 Correzioni di bug\n'"$fix"$'\n'
        [[ -n "$other" ]] && out+=$'## 🔧 Manutenzione\n'"$other"$'\n'
    else
        [[ -n "$feat" ]] && out+=$'## 🆕 New Features\n'"$feat"$'\n'
        [[ -n "$perf" ]] && out+=$'## ⚡ Improvements\n'"$perf"$'\n'
        [[ -n "$fix" ]] && out+=$'## 🐛 Bug Fixes\n'"$fix"$'\n'
        [[ -n "$other" ]] && out+=$'## 🔧 Maintenance\n'"$other"$'\n'
    fi
    echo "${out%$'\n'}"
}

if [[ -z "${FILTERED_COMMITS// }" ]]; then
    CHANGELOG="• nessun commit trovato"
else
    CHANGELOG=$(generate_release_notes "$FILTERED_COMMITS" "$VERSION" "$LANG_NOTES")
fi

printf '\n%b\n' "${BOLD}=== ${PROJECT_NAME} release ${VERSION} ===${RESET}"
if $DRY_RUN; then
    printf '%b\n' "${YELLOW}[DRY RUN — no files or Git refs will be changed]${RESET}"
fi
info "Current version: ${CURRENT_VERSION} -> ${VERSION}"
info "Release tag: ${TAG_VERSION}"
info "Branch: ${MAIN_BRANCH} · Platform: ${PLATFORM} · Notes: ${LANG_NOTES}"
info "Commits since: ${LATEST_TAG:-repository start}"
sep
printf '%s\n' "$CHANGELOG"
sep

if $DRY_RUN; then
    ok "Dry run complete."
    exit 0
fi

if [[ -z "$REQUESTED_VERSION" ]]; then
    read -rp "$(printf '%b' "${BOLD}Release ${VERSION}?${RESET} [s/N] ")" CONFIRM
    CONFIRM=${CONFIRM:-N}
    [[ "${CONFIRM,,}" == "s" || "${CONFIRM,,}" == "si" || "${CONFIRM,,}" == "sí" || "${CONFIRM,,}" == "y" ]] || {
        warn "Release cancelled."
        exit 0
    }
else
    # Keep the NPQ-style preview/edit loop for the notes themselves.
    while true; do
        read -rp "$(printf '%b' "Continue with release ${BOLD}${VERSION}${RESET}? [s(i)/N(o)/e(dita note)] ")" CONFIRM
        CONFIRM=${CONFIRM:-N}
        if [[ "${CONFIRM,,}" == "n" ]]; then
            warn "Release cancelled."
            exit 0
        elif [[ "${CONFIRM,,}" == "e" ]]; then
            TMP_EDIT=$(mktemp /tmp/versiona_edit_XXXX.md)
            printf '%s\n' "$CHANGELOG" > "$TMP_EDIT"
            ${EDITOR:-nano} "$TMP_EDIT"
            CHANGELOG=$(cat "$TMP_EDIT")
            rm -f "$TMP_EDIT"
            info "Release notes edited."
        elif [[ "${CONFIRM,,}" == "s" ]]; then
            break
        else
            warn "Invalid choice. Enter s (yes), n (no) or e (edit)."
        fi
    done
fi

# ── Update VERSION (+ any EXTRA_UPDATE_FILES) ───────────────────────────────
info "Updating VERSION to ${VERSION}..."
printf '%s\n' "$VERSION" > VERSION
git add VERSION

for f in ${EXTRA_UPDATE_FILES[@]+"${EXTRA_UPDATE_FILES[@]}"}; do
    if [[ -f "$f" ]]; then
        sed -i "s/${CURRENT_VERSION//./\\.}/${VERSION}/g" "$f" && git add "$f" || true
        info "Updated extra file: ${f}"
    fi
done

# OXIPAD_SKIP_VERSION_BUMP: the pre-commit hook must not bump the release version
# (see tools/git-hooks/pre-commit), so VERSION stays exactly as set here.
OXIPAD_SKIP_VERSION_BUMP=1 git commit -m "chore: release ${VERSION}"
ok "Release commit created."

git tag -a "$TAG_VERSION" -m "${PROJECT_NAME} ${VERSION}" -m "$CHANGELOG"
ok "Tag ${TAG_VERSION} created."

info "Pushing ${MAIN_BRANCH} and ${TAG_VERSION}..."
git push origin "$MAIN_BRANCH"
git push origin "$TAG_VERSION"
ok "Push complete."

# ── Publish the GitHub/GitLab release (tolerant to a CI-created release) ────
NOTES_FILE="$(mktemp)"
trap 'rm -f "$NOTES_FILE"' EXIT
printf '## %s %s\n\n%s\n' "$PROJECT_NAME" "$VERSION" "$CHANGELOG" > "$NOTES_FILE"

print_notes_fallback() {
    echo ""
    echo "── Release notes ────────────────────────────────────"
    echo "## ${PROJECT_NAME} ${VERSION}"
    echo ""
    cat "$NOTES_FILE"
    echo "─────────────────────────────────────────────────────"
}

case "$PLATFORM" in
    github)
        if command -v gh >/dev/null 2>&1; then
            if gh release view "$TAG_VERSION" >/dev/null 2>&1; then
                gh release edit "$TAG_VERSION" \
                    --title "${PROJECT_NAME} ${VERSION}" \
                    --notes-file "$NOTES_FILE"
                ok "Existing GitHub release updated."
            else
                gh release create "$TAG_VERSION" \
                    --title "${PROJECT_NAME} ${VERSION}" \
                    --notes-file "$NOTES_FILE"
                ok "GitHub release published."
            fi
        else
            warn "GitHub CLI (gh) not found. Publish manually at:"
            echo "  https://github.com/$(git remote get-url origin 2>/dev/null | sed 's|.*github.com[:/]||;s|\.git$||')/releases/tag/${TAG_VERSION}"
            print_notes_fallback
        fi
        ;;
    gitlab)
        if command -v glab >/dev/null 2>&1; then
            glab release create "$TAG_VERSION" \
                --name "${PROJECT_NAME} ${VERSION}" \
                --notes-file "$NOTES_FILE"
            ok "GitLab release published."
        else
            warn "GitLab CLI (glab) not found. Publish manually on GitLab → Releases."
            print_notes_fallback
        fi
        ;;
    none)
        warn "No remote platform detected; the tag is local only."
        print_notes_fallback
        ;;
esac

# ── Refresh the locally installed binary ────────────────────────────────────
if [[ "$SKIP_INSTALL" == true ]]; then
    info "Skipping local install (--no-install)."
elif [[ -x "./install.sh" ]]; then
    info "Refreshing the local install with ./install.sh..."
    ./install.sh
    ok "Local binary updated: $(command -v oxipad || echo '~/.local/bin/oxipad')."
else
    warn "./install.sh not found; skipping local install."
fi

printf '\n%b\n' "${GREEN}${BOLD}=== ${PROJECT_NAME} ${VERSION} released successfully! ===${RESET}"
