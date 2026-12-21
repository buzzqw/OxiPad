# Linux Release

Published assets (GitHub Releases, in-app updater) are built
**only in Docker**, never on the local machine:

```bash
./tools/release.sh            # tag from VERSION
./tools/release.sh v1.0.99    # explicit tag
```

Why: `docker/Dockerfile.release` uses the Ubuntu 22.04 base
(glibc **2.35**) — the lowest version that still covers a supported,
widely used distribution (Ubuntu 22.04 LTS, Debian 12+, Fedora 37+; going
down to 2.31 would target only unsupported systems). Local builds
on a rolling distribution (e.g. CachyOS, glibc 2.44) produce binaries that do
not start on those machines (`version 'GLIBC_2.44' not found`); local builds
remain available for development, testing and personal use (`./install.sh`),
but must never go into `dist/`.

The gate is twofold: the Dockerfile checks the GLIBC ceiling at the end of the
build (argument `GLIBC_MAX`, default `2.35`) and `tools/release.sh` +
`tools/package-release.sh` re-check it on the host before writing
the assets. If the gate fails, the asset cannot be published.

Output in `dist/`:

- `oxipad-<tag>-linux-x86_64` (+ `.sha256`) — raw binary for the updater
- `oxipad-<tag>-linux-x86_64.tar.gz` (+ `.sha256`) — binary + documentation

## Publication checklist (correct and complete release)

A release is "complete" only when every item is verified:

1. Tree committed and pushed to `master`; `VERSION` = tag to publish.
2. `./tools/release.sh` (Docker): GLIBC ≤ 2.35 gate in the image and on the
   host, and the binary's `--version` reports the real commit (not `unknown`).
3. Tag `v<version>` pushed: starts the Windows workflow that attaches
   `oxipad-<tag>-windows-x86_64.exe` (+ `.sha256`) to the release.
4. GitHub release `OxiPad <version>` with the 4 Linux assets
   (`gh release create v<version> dist/oxipad-<tag>-linux-x86_64*`).
   Release notes must be in **English** and cover **everything done since
   the previous published release** (`git log v<previous>..v<new>`), not
   only the last commits.
5. Wait for the Windows workflow to be `success` and verify that
   all 6 assets are present on the release page.
6. `sha256sum -c` on the downloaded assets (or in `dist/`) before announcing.

Manual check of the ceiling on an existing binary:

```bash
objdump -T <binary> | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -1
```
