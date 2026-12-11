# Feature ledger

> "Complete" is not a percentage: it is a verifiable list of
> features, each with a state and a test that really exists. The
> ledger is the document that makes requirement `C1` demonstrable.

File: [`ledger.toml`](ledger.toml). Validation:
`python3 tools/ledger_check.py --strict` (also
`tools/ledger_acceptance.py`); `docs/storico/verifica.md` has the
historical procedure.

## 1. Where entries come from

The ledger was seeded semi-automatically from four sources, then
reviewed by hand (automatic deduplication produces useless entries):

1. **The manuals** (`MANUAL_EN.md`, archived Italian manuals): one
   entry per feature described in an operational section.
2. **The code** (`ui/main_window.py`, `addAction`, `triggered.connect`):
   one entry per user-reachable action.
3. **The settings** (`config/settings.py`): one entry per key.
4. **The i18n strings** (`i18n/en.json`, 2064 keys): catch features
   that points 1 and 2 missed.

## 2. Schema

```toml
schema = 1

[[feature]]
id = "latex.lexer"              # area.feature, stable, never reused
title = "Highlighting LaTeX"    # user-facing name
area = "latex"                  # latex | editor | build | ui | plugin | data | platform
source = ["editor/lexer_latex_custom.py", "native/latex_native.cpp"]
crate = "oxi-latex-lexer"        # empty until assigned
state = "todo"                  # see §3
requirements = ["P5"]           # IDs in docs/storico/requisiti.md
tests = []                      # test paths that must exist
divergences = []                # IDs in docs/divergences.md
notes = ""
```

## 3. States

| State | Meaning | Validation rule |
|---|---|---|
| `todo` | inventoried, not started | — |
| `spec` | signatures/behaviour written, no body | — |
| `test` | tests ported, failing | tests must exist |
| `port` | implementation present, tests green | tests must exist and pass |
| `review` | diff reviewed against the Python reference | — |
| `done` | closed | tests exist **and** pass; requirements satisfied |
| `cut` | will not be ported | must have a decision in the approved cuts |

Moving to `done` is the only transition requiring objective proof:
**the test exists, the test passes, the requirement is measured**.

## 4. CI validation

`tools/ledger_check.py` verifies:

- unique `id`, `area.name` format, allowed area;
- `state` in the enum;
- every `requirements[*]` exists in `docs/storico/requisiti.md`;
- every `tests[*]` exists on disk for states `test`, `port`,
  `review`, `done`;
- every `crate` exists in `crates/` (or is planned);
- every `source[*]` exists in the archived 2.3.0 tree;
- every `cut` entry has a reference in `docs/storico/decisioni.md` §4;
- no `done` entry without tests;
- `divergences[*]` exist in `docs/divergences.md`.

```bash
python3 tools/ledger_check.py
python3 tools/ledger_check.py --strict
```

## 5. Anti-patterns

- **The ledger as a survey.** Entries are not "what we think is
  needed": they are features that exist in 2.3.0 or were explicitly
  approved as new.
- **The ledger as an excuse.** An entry too large to verify must be
  split into sub-entries.
- **`done` without tests.** The most common way to lie to yourself.
- **Duplicate entries** with different names for the same feature:
  deduplication is human work, not automatic.

## 6. Relation to the v1 plan

The v1 plan spoke of a "Feature Ledger" with neither schema nor
validation. Here the difference is that the ledger **fails the
build** if a `done` entry has no test. That is what turns
"complete" from an adjective into a requirement.
