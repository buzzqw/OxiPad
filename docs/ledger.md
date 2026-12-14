# Feature ledger

> "Complete" is not a percentage: it is a verifiable list of
> features, each with a state and a test that really exists. The
> ledger is the document that makes requirement `C1` demonstrable.

File: [`ledger.toml`](ledger.toml). Validation:
`python3 tools/ledger_check.py --strict` (also
`tools/ledger_acceptance.py`).

## 1. Where entries come from

Entries are written and reviewed by hand (automatic deduplication produces
useless entries), using four sources:

1. **The manuals** (`MANUAL_EN.md`): one entry per feature described in an
   operational section.
2. **The code** (`crates/oxi-desktop/src/menu.rs`): one entry per
   user-reachable action.
3. **The settings** (`crates/oxi-config/src/schema.rs`): one entry per key.
4. **The i18n strings** (`assets/i18n/*.yaml`): catch features that points 1
   and 2 missed.

## 2. Schema

```toml
schema = 1

[[feature]]
id = "latex.lexer"              # area.feature, stable, never reused
title = "Highlighting LaTeX"    # user-facing name
area = "latex"                  # latex | editor | build | ui | plugin | data | platform
source = ["crates/oxi-latex-lexer/src/lib.rs"]
crate = "oxi-latex-lexer"        # empty until assigned
state = "todo"                  # see §3
tests = []                      # test paths that must exist
notes = ""
```

## 3. States

| State | Meaning | Validation rule |
|---|---|---|
| `todo` | inventoried, not started | — |
| `spec` | signatures/behaviour written, no body | — |
| `test` | tests ported, failing | tests must exist |
| `port` | implementation present, tests green | tests must exist and pass |
| `review` | implementation reviewed | — |
| `done` | closed | tests exist **and** pass |
| `cut` | will not be implemented | — |

Moving to `done` is the only transition requiring objective proof:
**the test exists, the test passes, the behaviour is measured**.

## 4. CI validation

`tools/ledger_check.py` verifies:

- unique `id`, `area.name` format, allowed area;
- `state` in the enum;
- every `tests[*]` exists on disk for states `test`, `port`,
  `review`, `done`;
- every `crate` exists in `crates/` (or is planned);
- every `source[*]` exists on disk;
- no `done` entry without tests.

```bash
python3 tools/ledger_check.py
python3 tools/ledger_check.py --strict
```

## 5. Anti-patterns

- **The ledger as a survey.** Entries are not "what we think is needed":
  they are features OxiPad provides or explicitly plans.
- **The ledger as an excuse.** An entry too large to verify must be
  split into sub-entries.
- **`done` without tests.** The most common way to lie to yourself.
- **Duplicate entries** with different names for the same feature:
  deduplication is human work, not automatic.

## 6. Why the ledger

"Complete" is not an adjective: the ledger **fails the build** if a `done`
entry has no test. That is what makes completion verifiable.
