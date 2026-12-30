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

- `oxipad-<tag>-linux-x86_64` (+ `.sha256`, `.sig`) — raw binary for the updater
- `oxipad-<tag>-linux-x86_64.tar.gz` (+ `.sha256`, `.sig`) — binary + documentation

## Update signing key

Updates are signed with Ed25519. The signature covers the release tag, the
asset file name and the asset's SHA-256 digest (domain
`oxipad-update-v1\0`, fields separated by NUL):

```text
oxipad-update-v1\0<tag>\0<asset-name>\0<sha256-hex>
```

- **Public key:** `assets/keys/update-ed25519.pub` (64 hex characters). It is
  committed to the repository and embedded at compile time in every build of
  OxiPad (`oxi-release`), so a release cannot be built without it and it
  cannot be forgotten like a build argument. It is not secret: losing it is
  harmless, because it can be regenerated from the private key
  (`oxipad-release-sign pubkey <key.pk8>`) or copied from any released
  binary. Rotating it requires shipping a new OxiPad release whose embedded
  key trusts the new signatures.
- **Private key:** never commit it. The default local path is
  `~/.config/oxipad-release/update-ed25519.pk8` (mode `0600`); override it
  with `OXIPAD_UPDATE_SIGN_KEY`. Keep at least one offline backup (encrypted
  USB key or password manager). If the private key is lost, new releases
  cannot be signed and installed by existing versions until a new key is
  embedded in a release signed by the old key.
- **Windows asset:** the workflow needs the repository secret
  `OXIPAD_UPDATE_SIGN_KEY_B64` (the PKCS#8 private key, base64-encoded on one
  line). It compares the derived public key with
  `assets/keys/update-ed25519.pub` before signing.
- **Local tooling:**

  ```bash
  cargo run --profile fast -p oxi-release --bin oxipad-release-sign -- \
      generate ~/.config/oxipad-release/update-ed25519.pk8
  cargo run --profile fast -p oxi-release --bin oxipad-release-sign -- \
      pubkey ~/.config/oxipad-release/update-ed25519.pk8
  cargo run --profile fast -p oxi-release --bin oxipad-release-sign -- \
      verify-update v1.0.175 dist/oxipad-v1.0.175-linux-x86_64
  ```

## Publication checklist (correct and complete release)

A release is "complete" only when every item is verified:

1. Tree committed and pushed to `master`; `VERSION` = tag to publish.
2. `./tools/release.sh` (Docker): GLIBC ≤ 2.35 gate in the image and on the
   host, and the binary's `--version` reports the real commit (not `unknown`).
   It also signs the raw binary and tarball with the update key and verifies
   that the key matches `assets/keys/update-ed25519.pub`.
3. Tag `v<version>` pushed: starts the Windows workflow that attaches
   `oxipad-<tag>-windows-x86_64.exe` (+ `.sha256`, `.sig`) to the release.
4. GitHub release `OxiPad <version>` with the 6 Linux assets
   (`gh release create v<version> dist/oxipad-<tag>-linux-x86_64*`).
   Release notes must be in **English** and cover **everything done since
   the previous published release** (`git log v<previous>..v<new>`), not
   only the last commits.
5. Wait for the Windows workflow to be `success` and verify that
   all 9 assets are present on the release page (binary, `.sha256`, `.sig`
   for Linux raw/tarball and Windows `.exe`).
6. `sha256sum -c` on the downloaded assets (or in `dist/`) and
   `oxipad-release-sign verify-update <tag> <asset>` on the signed binaries
   before announcing.

Manual check of the ceiling on an existing binary:

```bash
objdump -T <binary> | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -1
```
