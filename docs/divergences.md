# Divergences

> Every behavioural difference vs 2.3.0 is a decision, not an
> accident. This file is the register. An undocumented divergence
> is a bug.

## 1. Three divergence classes

| Class | Definition | Who decides | What is needed |
|---|---|---|---|
| **A — Behaviour** | the function does something different | maintainer | explicit approval + test pinning the new behaviour |
| **B — Output** | same function, different output format | agent, with documentation | user-impact analysis + corpus test |
| **C — Bug** | 2.3.0 is wrong and must not be replicated | maintainer | bug report, verification, ledger note |

Rule: a class-A divergence is never chosen during porting. A
class-C bug is never fixed silently.

## 2. Known substitutions (a-priori policy)

| Area | 2.3.0 | Rust port | Class | Policy |
|---|---|---|---|---|
| Regex | `re` (Python) | `oxi-regex` (Python-compatible) | B | compatibility by construction; differences on `\b`, case folding, conditionals → documented DIVs |
| Markdown | `markdown` | native renderer | B | HTML may differ; preview must stay correct; comparison corpus |
| Encoding | `chardet` | `chardetng` | B | choices must coincide on the corpus; explicit encoding when in doubt |
| Diff | `difflib` | Rust diff | B | hunks may group differently: compare edits, not blocks |
| Code highlight | Pygments | `oxi-syntax` tables | B | token boundaries change; the style→semantic map counts |
| PDF | PyMuPDF (AGPL) | hayro + krilla | B | text-extraction order differs; string search must stay stable |
| Spellcheck | `pyspellchecker` | Rust dictionaries | B | different dictionaries/suggestions by construction |
| Spreadsheet formulas | `openpyxl` (values) | value-only import | B / cut | if the engine is not a requirement, read saved values |
| DOCX | `mammoth` | Rust import | B | different pagination; text must coincide |
| Encrypted headers | `cryptography` | RustCrypto | **A** | byte-for-byte: if it does not match, do not release (S10) |

## 3. Register

| ID | Area | Class | What differs | User impact | Status | Test |
|---|---|---|---|---|---|---|
| DIV-001 | regex | B | Unicode case folding and `\b` in edge cases | search may find/miss rare cases | planned | — |
| DIV-002 | markdown | B | Generated HTML vs 2.3.0 | slightly different preview | planned | — |
| DIV-003 | encoding | B | Encoding choice on ambiguous files | possible reopen with different encoding | planned | — |
| DIV-004 | diff | B | Hunk grouping | different comparison view | planned | — |
| DIV-005 | highlight | B | Token boundaries | different colouring of an edge case | planned | — |
| DIV-006 | pdf | B | Text-extraction order | selection/search on pathological PDFs | planned | — |
| DIV-007 | spellcheck | B | Suggestions and dictionaries | different proposed corrections | planned | — |
| DIV-008 | spreadsheet | B | Formula evaluation | saved values only if no engine | planned | — |
| DIV-009 | highlight LaTeX | C | Frozen C++ math mode used `{newline, $, \\}` as stop set; Python uses the full `%\\${}[]` + newline. E.g. `$}%`: Python colours `%` as comment (4), C++ as math (5) | none if the Rust kernel is used | noted, C++ frozen | historical oracle test |
| DIV-010 | crypto | B | XOR with empty password: Python raises `ZeroDivisionError`, Rust an explicit error. AEAD envelopes raise the same `InvalidTag` | none: both are UI-handled exceptions | accepted | `oxi-crypto` tests |
| DIV-011 | regex | B | Python `$` also matches before a final newline; Rust only at end of text | a `foo$` search may miss the last line | planned | to add |
| DIV-012 | regex | B | IGNORECASE folding: Python matches `[a-z]` against `İ` (and similar), the Rust path does not | case-insensitive search on special-folding characters | accepted | `oxi-regex` tests |
| DIV-013 | project | B | `oxi-latex-project` decodes files as UTF-8 with replacement; Python uses `chardet`/markers | non-UTF-8 sources with commands/comments in non-ASCII bytes | accepted until encoding reaches the kernel | `oxi-latex-project` tests |
| DIV-014 | encoding | B | WHATWG labels: where `chardet` 5.2.0 says `ISO-8859-1` the kernel says `windows-1252`; `GB2312` → `GBK`. Decoded bytes coincide | different name in the status bar; no data loss | accepted | `crates/oxi-encoding/tests/detect.rs` |
| DIV-015 | encoding | C | GB18030 characters outside GBK (4-byte sequences, e.g. `𠀀`): `chardet` says `GB2312`, decoding fails and 2.3.0 falls back to Latin-1 (mojibake). The kernel tries GBK then gb18030 and picks what round-trips: `gb18030` | the Chinese file opens readable instead of Latin-1 mojibake | **approved (ADR-0010)** | fixture `gb18030.bin` |
| DIV-016 | encoding | B | Russian KOI8-R text: `chardet` says `KOI8-R`, `chardetng` `KOI8-U`. Identical letters; 8 bytes differ (0xA4, 0xA6, 0xA7, 0xAD, 0xB4, 0xB6, 0xB7, 0xBD) | only a KOI8-R file with box-drawing characters shows them as Ukrainian letters | accepted | `crates/oxi-encoding/tests/detect.rs` |
| DIV-017 | encoding | A (ADR-0010) | Unsafe candidate: 2.3.0 always falls back to a decodable encoding (finally Latin-1); the kernel flags `needs_review` and opens read-only when the `chardetng` candidate fails strict decode + round-trip | the file opens read-only with U+FFFD instead of editable mojibake | decided by ADR-0010; UI wiring pending | `crates/oxi-encoding/tests/detect.rs` |
| DIV-018 | highlight code | B | The OxiPad window restarts from the last blank line within 400 lines / 64 KiB; a comment block or string crossing that limit may be coloured as at file start | colour only, no data: very dense code files with huge blocks | accepted as window limit | `crates/oxi-editor/src/highlight.rs` |
| DIV-019 | build | B | OxiPad adds the `build/engine` key (`latexmk`/`pdflatex`), absent from 2.3.0 config; it is a quick profile and does not replace the full 2.3.0 profiles | the user can pick the default engine; full profiles remain available | planned | `crates/oxi-desktop/src/settings.rs` |
| DIV-020 | highlight | B | RST `.. code:: <alias>` blocks naming a Pygments alias outside the 32 exported lexers (e.g. `brainfuck`) render as a single `Literal.String` token instead of being tokenized by that lexer; a truly nonexistent alias coincides with Pygments' `ClassNotFound` fallback. Upstream 2.3.0 used the native QScintilla LexRest lexer, which has no Pygments-alias notion at all | code samples in such blocks lose syntax colours; menu item and `.rst` highlighting otherwise identical | accepted | `crates/oxi-syntax/tests/fixture.rs::rst_unknown_code_alias_is_a_single_string_token` |
| DIV-021 | menu | B | OxiPad menubar carries approved extras with no upstream counterpart (ADR-0013): conditional LaTeX/Markdown top-level menus, Typst/Rust templates, clipboard history, line ops, colour marks, panel-tab submenus, dark-theme toggle, preview position, MathPreview, table dialog, reference checker, build-profile/SyncTeX/LSP-completion leaves, MRU window entry, Help shortcuts entry; grouping/separators follow the native layout where extras are interleaved | more entries than 2.3.0 in those menus; every upstream leaf, submenu node and shortcut is preserved (460/464, 4 `non-applicabile`) | accepted (ADR-0013) | `crates/oxi-desktop/src/menu_audit.rs::notepadpq_parity`, `::every_menu_item_works` |

When a divergence becomes real, add: concrete input, Python output,
Rust output, motivation, approval, and a link to the pinning test.

## 4. How to register (procedure)

1. Reproduce with a minimal input that fits in a test.
2. Classify (A, B or C) and propose the policy.
3. If B: write the test documenting the difference, update the
   register, add the ID to the ledger (`divergences = ["DIV-00x"]`).
4. If A or C: **stop** and ask the maintainer. Do not merge.

## 5. What is not a divergence

- A bug introduced by the port: fix it, do not document it.
- A style or architecture choice.
- A new feature: not a divergence, it is an out-of-ledger feature
  (and must be approved).
