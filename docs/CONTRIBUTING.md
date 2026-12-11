# Contributing

Thanks for your interest. Before opening a pull request, read
[`AGENTS.md`](../AGENTS.md) (the golden rules apply to humans too)
and the decision records in [`adr/`](adr/): some choices should not
be changed with a PR.

## Commit sign-off (DCO)

Every commit must be signed off under the
[Developer Certificate of Origin 1.1](https://developercertificate.org/).
Add to the message:

```
Signed-off-by: Firstname Lastname <email@example.com>
```

`git commit -s` does it automatically. The `Signed-off-by` declares
that you have the right to contribute the code and that you accept
its distribution under the project licence.

**Why**: the project may change licence or offer commercial licences
in the future. Without contributor-rights tracking that would not be
possible. If you do not want to sign off, you can still open issues
and propose patches there instead of pull requests.

## Licence of contributions

The whole repository is distributed under **Apache-2.0** (see
[`LICENSE`](../LICENSE) and [`NOTICE`](../NOTICE)). With the
`Signed-off-by` you accept distribution of your contribution under
that licence.

Do not copy 2.3.0 code into the new crates — not for licence reasons,
but because the port is a test-verified reimplementation: we port
behaviour, not text.

## Before a pull request

```bash
cargo test --release --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
python3 tools/ledger_check.py --strict
```

If any of these fail, the PR is not ready. Tests must use
`OXIPAD_HOME` pointing at a temporary directory, never the real
config. If you found a bug in 2.3.0 behaviour, do not fix it
silently: open an entry in [`divergences.md`](divergences.md).
