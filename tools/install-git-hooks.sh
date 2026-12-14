#!/usr/bin/env bash
# Installa gli hook git versionati in tools/git-hooks/.
set -euo pipefail

root=$(git rev-parse --show-toplevel)
chmod +x "$root/tools/git-hooks/pre-commit"
ln -sf ../../tools/git-hooks/pre-commit "$root/.git/hooks/pre-commit"
echo "hook installato: .git/hooks/pre-commit -> tools/git-hooks/pre-commit"
