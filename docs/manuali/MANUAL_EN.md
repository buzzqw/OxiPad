# OxiPad: User Manual

> Version 1.0.x: Advanced text editor based on **Rust/iced**
> Platforms: Linux (primary); Windows builds compile (`cargo check --target x86_64-pc-windows-gnu` passes for the editor/desktop crates when MinGW is present) but a full Windows run is not yet verified; macOS is untouched. See [Known limitations](#30-known-limitations).

---

## Table of Contents

1. [Startup and Interface](#1-startup-and-interface)
2. [File Management](#2-file-management)
3. [Text Editing](#3-text-editing)
4. [Find and Replace](#4-find-and-replace)
5. [Color Highlighting (Mark)](#5-color-highlighting-mark)
6. [Bookmarks](#6-bookmarks)
7. [View](#7-view) *(incl. Language Toolbar for Markdown/LaTeX)*
8. [Document](#8-document)
9. [Tools](#9-tools)
10. [Plugins](#10-plugins)
11. [Side and Bottom Panels](#11-side-and-bottom-panels)
12. [Multi-Cursor](#12-multi-cursor)
13. [Split View](#13-split-view)
14. [Sessions and Restore](#14-sessions-and-restore)
15. [Preferences](#15-preferences)
16. [Single Instance](#16-single-instance)
17. [LaTeX Support](#17-latex-support)
18. [Regular Expressions: Complete Reference](#18-regular-expressions-complete-reference)
19. [Keyboard Shortcuts: Summary](#19-keyboard-shortcuts-summary)
20. [LSP: Language Server Protocol](#20-lsp-language-server-protocol)
21. [AI Assistant](#21-ai-assistant)
22. [Spreadsheet](#22-spreadsheet)
23. [Rich Text Editor](#23-rich-text-editor)
24. [Advanced search](#24-advanced-search)
25. [Terminal](#25-terminal)
26. [Vim Mode](#26-vim-mode)
27. [Complete Menu Index (Appendix A)](#27-complete-menu-index-appendix-a)
28. [Complete Settings Key Reference (Appendix B)](#28-complete-settings-key-reference-appendix-b)
29. [Themes, Languages, Accessibility](#29-themes-languages-accessibility)
30. [Known Limitations](#30-known-limitations)
31. [User-defined Languages, Hex Editor, Crash Recovery](#31-user-defined-languages-hex-editor-crash-recovery)
32. [A Hidden Break](#32-a-hidden-break)

---

## 1. Startup and Interface

```bash
oxipad                         # opens with previous session or empty tab
oxipad file1.py file2.md       # opens the specified files
oxipad -g notes.txt:12:5       # opens notes.txt at line 12, column 5
oxipad -n scratch.txt          # opens in a new, separate window
oxipad -d before.txt after.txt # compares the two files
```

(The binary is built by `./install.sh` to `~/.local/bin/oxipad`, which also installs the desktop entry with an absolute `Exec` path so the applications-menu entry shows up even when `~/.local/bin` is not in the graphical session's `PATH`; the development builds are `target/fast/oxipad` and `target/release/oxipad`.)

Command-line options (`oxipad --help` prints this list):

| Option | Effect |
|---|---|
| `--version`, `-V` | Print the version and exit. |
| `--help`, `-h` | Show the help text and exit. |
| `-g`, `--goto FILE:LINE[:COL]` | Open `FILE` at the given line/column (`file:line:col` grammar; the column may be omitted). Repeatable; `-gFILE` and `--goto=FILE` work too. |
| `-n<line>` | Notepad++-style attached line number (digits attached to `-n`, e.g. `-n12 notes.txt`): open the next file at that line. |
| `-n`, `--new-window` | Start a separate instance/window with an isolated session, recovery data and single-instance socket (via an instance suffix). The settings file is still shared, so with several instances the last writer wins. |
| `-r`, `--reuse-window` | Reuse the open window (already the default; accepted for compatibility). |
| `-a`, `--add` | Add `FILE` to the open window (already the default; accepted for compatibility). |
| `-d`, `--diff FILE FILE` | Compare two files. |
| `--user-data-dir DIR` | Use `DIR` as the home for this launch (config/data/sessions below it), like `OXIPAD_HOME`. |
| `--plugins-dir DIR` | Use `DIR` as the folder of signed external plugins, like `OXIPAD_PLUGINS_DIR`. |
| `--disable-gpu` | CPU rendering: no GPU, no OpenGL/Vulkan driver involved. |
| `--status` | Print status information and exit (headless). |
| `--list-plugins` | List the installed signed external plugins and exit (headless). |
| `--install-plugin DIR` | Install a plugin from the folder `DIR` and exit (headless). |
| `--uninstall-plugin ID` | Remove the installed plugin with id `ID` and exit (headless). |
| `--no-session` | Start without restoring or saving the session; the existing session file is left untouched, and named sessions opened via the dialog are unaffected. |
| `--no-plugins` | Do not load signed external plugins; built-in plugins are unaffected. |
| `--` | Everything after it is treated as a file path. |

If OxiPad is already open, files are sent to the existing session without opening a second one; see [section 16](#16-single-instance). A launch forwarded to the running instance ignores `--no-session` and `--no-plugins`, which only affect a fresh start. Use `-n`/`--new-window` for a genuinely separate instance instead: it gets its own session/recovery/socket namespace via an instance suffix, while the settings file remains shared (last writer wins).

A directory argument opens as the file-browser root rather than a tab. A plain `file:12` positional argument is not a goto — use `-g` for that. Unknown options are treated as file paths (legacy behaviour), so use `--` for files whose names start with a dash.

![The main window editing a LaTeX document, with syntax highlighting, folding and the status bar](img/main-window.png)

*The main window: menubar, toolbar, tab bar, highlighting with fold markers, and the status bar (line/column, encoding, language, memory and CPU). Screenshots are recaptured by `tools/capture_manual.sh`.*

The interface consists of:

- **Menubar**: File / Edit / Text / Lines / Search / View / Document / Tools / Build&Run / Plugins / Window, plus a conditional **LaTeX** menu (LaTeX documents only) or **Markdown** menu (Markdown documents only), and Help. The **Help → Manual** entry opens this manual in the editor as a normal tab; **F1** (Context Help) opens context-sensitive help for the word under the cursor, or for the hovered entry when a menu or toolbar popup is open. Single letters and numbers under the cursor are ignored (the full section index is shown instead), and exact or word-start matches are listed before substring matches. Interface terms in every supported language (including partial ones such as Italian «Tipografia» → «Smart typography») are translated to English through the i18n tables before searching the English manual. In the help dialog, typing filters the index and `Enter` opens the first match; `Esc` or the close button dismisses it. The Help menu also holds **Context Help** (`F1`), **About OxiPad…**, **Check for Updates…**, **Open the Project on GitHub…**, **Support the Project (PayPal)…**, **Keyboard Shortcuts** and **Command Palette…**. Every leaf is listed in [Appendix A](#27-complete-menu-index-appendix-a).
- **Toolbar**: common actions with icons (Lucide icons are bundled under `assets/icons/lucide/`; the toolbar content is customizable via **View → Customize Toolbar…**, persisted in the `toolbar/items` key)
- **Tab bar**: one tab per open file; modified files show `*` in the title; `Ctrl+Tab` shows the MRU popup
- **Editor**: main text area with syntax highlighting, line numbers, fold margin, symbol margin (bookmarks), optional breadcrumbs bar, optional minimap strip drawn on the editor canvas (it is **not** a dock panel)
- **Statusbar**: line/column, encoding, line ending, zoom, insert mode; with selected text shows `(selection: N chars / M bytes, K lines)`
- **Dock panels**: twelve left tabs (File, Structure/Function List, Plugins, Search in Files, Project, Include, Git, JSON/XML Structure, Hex Viewer, Web Search, AI Assistant, FTP/SFTP/SMB Navigator), four bottom tabs (Build, Terminal, Clipboard, Data (CSV); index 2 is intentionally free), and a right-side Preview panel. Panels dock to any of the four areas and can be tabbed; see [section 11](#11-side-and-bottom-panels); any panel can also float over the editor inside the main window (drag its tab/title to the centre, or "Floating" in the header/tab context menu) or be detached into its own OS window ("Detach into window")

### Environment variables

OxiPad reads a small set of `OXIPAD_*` environment variables. They are optional overrides for scripts, tests and headless runs; normal interactive use needs none of them. Variables checked by presence (`var_os().is_some()`) are enabled by any value, including an empty one. Value variables are read at the point of use below, so changes usually require restarting OxiPad or the relevant operation.

#### Profile and paths

| Variable | Effect |
|---|---|
| `OXIPAD_HOME` | Roots configuration, data, sessions and plugins under one directory (`config/` and `data/` below it). It also namespaces the single-instance socket, so a different home can run a separate instance. |
| `OXIPAD_PLUGINS_DIR` | Overrides the folder of signed external plugins (like `--plugins-dir` for this launch). |
| `OXIPAD_INSTANCE_SUFFIX` | Appends a suffix to the single-instance socket and the session/recovery namespace, so a parallel instance can run under the same home and settings (like `-n`/`--new-window`). |
| `OXIPAD_MANUAL` | First candidate path for the built-in manual opened by **Help → Manual**. |
| `OXIPAD_PLUGIN_PUBKEY` | Build-time variable: embeds the official plugin-catalog public key in the binary. At runtime it is only a development fallback when no key is embedded. |

#### Behaviour toggles

| Variable | Effect |
|---|---|
| `OXIPAD_NO_UPDATE_CHECK` | Skips the online update check. |
| `OXIPAD_NO_OPEN` | `open_url()` does not launch `xdg-open`; it only reports the URL. Useful in tests and locked-down desktops. |
| `OXIPAD_NO_PRINT` | Disables sending print jobs (the print dialogs still work as previews). |
| `OXIPAD_NO_CLIPBOARD_IMAGE` | Disables clipboard image probing for smart paste. |
| `OXIPAD_GPU_PROBE_ALL` | Disables OxiPad's automatic Vulkan driver selection (the same opt-out as setting `WGPU_BACKEND` or `VK_LOADER_DRIVERS_SELECT` yourself). |

#### PDF preview, LSP and debugger

| Variable | Effect |
|---|---|
| `OXIPAD_PDF_RENDERER` | Forces the preview backend: `pdftoppm` (Poppler) or `hayro` (built-in Rust renderer). Beats the saved preference; invalid values fall back to the preference. |
| `OXIPAD_PDF_DEBUG` | Enables extra PDF-render diagnostics in the status/log output. |
| `OXIPAD_LSP_COMMAND` | Overrides the LSP server command for every file: a program name followed by whitespace-separated arguments, e.g. `OXIPAD_LSP_COMMAND="texlab"`. |
| `OXIPAD_DAP_COMMAND` | Overrides the DAP debug adapter for every file: a program name followed by whitespace-separated arguments, e.g. `OXIPAD_DAP_COMMAND="lldb-dap"`. |
| `OXIPAD_DAP_LAUNCH` | JSON object used as the DAP `launch` arguments when `OXIPAD_DAP_COMMAND` is set (defaults to `{"program": <file>, "cwd": <dir>}`). |

#### AI, database, FTP and web-service endpoints

These variables are mostly fallbacks/overrides for the built-in plugins and tools. Saved settings and the secret store remain the primary configuration in the desktop panels.

| Variable | Effect |
|---|---|
| `OXIPAD_AI_ENDPOINT` | Legacy AI plugin endpoint. Wins over the injected `ai_endpoint` setting. Ignored when the desktop AI panel supplies a provider (`ai_provider`). |
| `OXIPAD_AI_MODEL` | Legacy AI plugin model. Wins over the injected `ai_model` setting. Ignored on the panel-provider path. |
| `OXIPAD_AI_KEY` | Legacy AI plugin API key, used only when no `ai_api_key` was injected. Ignored on the panel-provider path. |
| `OXIPAD_DB_PATH` | Fallback SQLite file for the database plugin when no panel/injected `database` path is set. |
| `OXIPAD_DB_PASSWORD` | Fallback database password for the database plugin when no secret was injected. Never put real passwords in panel fields; prefer the secret store. |
| `OXIPAD_FTP_URL` | Fallback FTP/FTPS/SFTP URL for the FTP plugin when neither the URL field nor the selection provides one. |
| `OXIPAD_FTP_KNOWN_HOSTS` | Fallback SFTP `known_hosts` file, after the injected path. Defaults to `$TMPDIR/oxipad-known_hosts`. |
| `OXIPAD_LANGUAGETOOL_URL` | LanguageTool endpoint override. In the desktop panel it beats the saved endpoint; in the plugin the order is panel parameter → this variable → injected setting → `http://127.0.0.1:8081/v2/check`. |
| `OXIPAD_LANGUAGETOOL_LANG` | LanguageTool language for the plugin path, after the panel/injected language and before the `it` default. The desktop panel uses its setting. |
| `OXIPAD_WIKIPEDIA_API` | Overrides the Wikipedia API endpoint used by web search. |
| `OXIPAD_DUCKDUCKGO_URL` | Overrides the DuckDuckGo endpoint used by the built-in web-search plugin. |

#### Diagnostics and benchmarks

| Variable | Effect |
|---|---|
| `OXIPAD_P2_BENCH` | Runs the headless P2 benchmark (300 synthetic key+view iterations) and exits without opening the GUI. Checked after `--version`/`--help`. |
| `OXIPAD_P2_FILE` | File whose contents the P2 benchmark uses; otherwise it generates 1 MiB of synthetic text. |
| `OXIPAD_UI_BENCH` | Enables UI timing instrumentation for keystrokes/draws. |
| `OXIPAD_UI_BENCH_OUT` | CSV output path for UI benchmark samples (default `./oxipad-ui-bench.csv`, appended). |
| `OXIPAD_UI_BENCH_DEBUG` | Prints UI benchmark debug lines. |
| `OXIPAD_UI_BENCH_NO_DEBOUNCE` | Disables outline/preview debounce for A/B benchmark runs. |

Internal variables set by OxiPad itself or used only by the test harness (`OXIPAD_BIB_BACKEND` for child BibTeX processes, `OXIPAD_VERSION`/`OXIPAD_GIT_HASH` at build time, and the `OXIPAD_*_TEST` gates) are not user configuration and are intentionally not documented as features.

---

## 2. File Management

| Action | Shortcut |
|---|---|
| New file | `Ctrl+N` |
| Open file | `Ctrl+O` |
| Open selected file in editor | `Shift+Ctrl+O` |
| Save | `Ctrl+S` |
| Save as | (nessuna) |
| Save all | `Shift+Ctrl+S` |
| Reload from disk | `Ctrl+Shift+R` |
| Local history… | (none) — snapshots of the file on disk, restorable |
| Diff with saved file | (none) — compares the in-memory buffer with the file on disk |
| Restore As → Reload from Disk / Recent Files | (none) — reload, or reopen a recent file into this tab |
| Open recent file… | (none) — pick a recent file for the current tab (Restore As → Recent Files) |
| File properties | `Ctrl+Shift+V` |
| Page setup | (none) — paper, orientation, margins (mm), pages per sheet, print order |
| Print | `Ctrl+P` |
| Print preview | (none) |
| Generate PDF | (none) |
| Export as… | (none) — e.g. PDF/DOCX/ODT/HTML where a converter is available |
| Close tab | `Ctrl+W` |
| Close others | (none) — enabled only with more than one tab |
| Close all | `Ctrl+Shift+W` |
| Exit | `Ctrl+Q` |

On Markdown documents, **Generate PDF** (and the Markdown toolbar's **→ PDF** button) first asks whether to generate the PDF **from the formatted preview** (headings, lists, tables, code and local images) or **from the text file** (the unformatted Markdown source).

Save / Save As / Save All / Reload / Local History / Diff with saved file / Properties / Page Setup / Print / Print Preview / Generate PDF / Export as… / Close / Close All are enabled only when a document is open; Reload, Local History and Diff additionally require a path on disk, and Close Others requires at least two tabs. **Recent Files** shows up to 15 entries (`N  name — parent folder`), plus **Clear list** when non-empty; pinned paths (`file/pinned_paths`) stay at the top. The cap is `file/recent_max` (default 20).

### Recent Files
**File → Recent Files** shows the last opened files. Click to reopen. The maximum count is configurable in Preferences.
Right-click a file to **pin** it at the top of the list or unpin it.

### Quick Tab Switching (`Ctrl+Tab`)
Hold `Ctrl` and press `Tab` to open the tab popup in most-recently-used (MRU) order. Press `Tab` again to move forward, `Shift+Tab` to move backward, then release `Ctrl` to confirm; `Esc` cancels.

### New from Template
**File → New from Template** creates a file with a ready-made header for: Python, HTML, Markdown, Bash, C/C++, JavaScript, Rust, Typst, and LaTeX (with its own sub-submenu: **article**, **beamer**, **report**).

### Drag & Drop
Drag one or more files directly onto the window or editor to open them.

### External Change Detection
OxiPad watches open files with a lightweight metadata poller (under one second) and also checks immediately whenever the window gains focus.

When another program modifies an open file, a dialog asks what to do:

- **Reload from disk** replaces the buffer with the file, keeping the cursor position.
- **Show differences** opens [Compare & Merge](#compare--merge) with your document as **A** and the file on disk as **B**: step through the differences, take them one at a time with **Copy B ➔ A**, then **✅ Apply changes to editors**. The document is then marked as modified, ready to be saved.
- **Keep my version** (or `Esc`) leaves the buffer as it is and marks it as modified: saving overwrites the external version.
- **Close without saving** appears only when the document has unsaved changes.

Files in background tabs without unsaved changes show a notice, and the dialog appears when you switch to that tab. If several files need an answer, the dialogs appear one after another. If the file was rewritten with the same text, nothing is asked. PDF and database tabs only show the notice.

If **Reload files changed on disk** (`file/autoreload_on_change`, off by default) is enabled in Preferences → File, documents without unsaved changes reload automatically and the status bar confirms it; documents with unsaved changes always ask.

Saving from OxiPad refreshes the tracked file stamp, so OxiPad's own writes are not reported as external changes.

### Large Files and Paged Mode
Very large files (≥ 64 MB, `MAPPED_SNAPSHOT_MIN_BYTES`) open on a memory mapping in piece mode: the first edit no longer copies the file, search streams in 8 MB line-aligned windows, and saving streams the pieces to a temporary file and renames it. In piece mode there are **no** syntax colours, folding or local completion (the status bar shows «⚠ Huge file» with a tooltip); Replace All and a few rare commands (Vim registers, sorting) may still build one full copy, and a regex match longer than 64 KB across two search windows can be missed. See [Known limitations](#30-known-limitations).

- **Save / Save as**: stream the pieces to a temporary file in the same folder, sync, keep permissions, and rename over the original.

Operations that require the whole document, such as some global transformations and sorting all lines, are disabled or limited to the current page.

---

## 3. Text Editing

### Basic Operations

| Action | Shortcut |
|---|---|
| Undo | `Ctrl+Z` |
| Redo | `Ctrl+Y` |
| Cut | `Ctrl+X` |
| Copy | `Ctrl+C` |
| Paste | `Ctrl+V` |
| Select all | `Ctrl+A` |
| Delete selection | `Del` |
| Copy file path | (none) |
| Copy file name | (none) |
| Insert date/time | (none) |
| Word count | (none) |
| Word frequency | (none) |
| Sort lines (dialog) | (none) |
| Duplicate line | (none) |
| Delete line | `Ctrl+Shift+K` |
| Move line up / down | (none) |
| Column Editor | `Alt+C` |

The last four entries are the **Edit → Duplicate line / Delete line / Move line up / Move line down** items (writable documents only; Delete line is `Ctrl+Shift+K`). Undo/Redo require a writable document; Cut additionally requires a selection, Copy a selection, Paste/Delete a writable document, Copy file path/name a document with a path. The **Edit → Multi-cursor** submenu holds Select next/all occurrences, Add cursor above/below, Insert incremental numbers (writable only) and Remove extra cursors — see [section 12](#12-multi-cursor).

**Numeric keypad**: with Num Lock on, the keypad types digits and the decimal separator; with Num Lock off, its keys move the cursor (`Home`, `End`, arrows, `PgUp`, `PgDn`) or act as `Ins`/`Del`.

**Copy file path / Copy file name**: copies the full path of the current file, or just the filename (without directory), to the clipboard. Useful for pasting into a terminal or another document.

**Insert date/time**: inserts the current date and time at the cursor position in ISO format `YYYY-MM-DD HH:MM:SS` (e.g. `2026-05-12 14:30:00`).

**Word count**: shows a dialog with the number of characters, words, and lines. If text is selected, counts only the selection; otherwise counts the entire document.

### Word Frequency

**Edit → Word Frequency** analyzes the document (or selection) and shows a table with the top 50 most frequent words sorted by occurrence count. The dialog also reports the total number of words and the number of distinct (unique) words. Words are compared case-insensitively. Useful for detecting redundancy in technical or literary texts.

### Sort Lines

**Edit → Sort Lines** opens a dialog with five sorting criteria:

| Criterion | Effect |
|---|---|
| Alphabetical ascending (A→Z) | Standard lexicographic order |
| Alphabetical descending (Z→A) | Reverse order |
| By length ascending | Shorter lines first |
| By length descending | Longer lines first |
| Random | Shuffle lines randomly |

The sort applies to the selection (if active) or the entire document.
Additional line operations (remove duplicates, remove empty lines, etc.) are in **Tools → Line Operations**.

### Column Editor (`Alt+C`)

Opens a dialog to insert values on multiple lines at the same column position. The insertion column is determined by the starting column of the current selection (or the cursor position if there is no selection). The dialog has two modes:

**Numbers mode**: generates a numeric sequence with the following options:
- **Initial value**: the number to start from (can be negative)
- **Increment**: how much to increase (or decrease) per line
- **Format**: Decimal, Hexadecimal, Octal, Binary
- **Padding**: minimum width with leading zeros (e.g. padding=3 → `001`, `002`)
- **Prefix / Suffix**: text added before/after each number (e.g. prefix `0x` → `0x1A`)

**Text mode**: inserts the same fixed text on all lines in the selected range.

A real-time preview shows the values that will be inserted before you confirm.

### Text Formatting

Accessible from **Edit → Format**:

| Action | Shortcut |
|---|---|
| Join lines | (none) |
| Hard wrap | (none) |
| Break long lines at N columns | (none) |
| UPPERCASE | (none) |
| lowercase | (none) |
| Title Case | (none) |
| Invert case | `Ctrl+Alt+U` |
| Toggle comment | `Ctrl+E` |
| Comment lines | (none) |
| Uncomment lines | (none) |
| Indent | `Ctrl+Shift+I` |
| Unindent | `Ctrl+U` |
| Smart indentation | (none) |
| Remove trailing spaces | (none) |
| Tabs to spaces | (none) |
| Spaces to tabs | (none) |
| Bold (Markdown/LaTeX) | `Ctrl+B` |
| Italic (Markdown/LaTeX) | `Ctrl+I` |
| Strikethrough (Markdown/LaTeX) | `Ctrl+Shift+X` |
| Wrap in Environment / HTML Tag | `Alt+E` |
| Wrap selection in quotes/brackets/backticks | (none) |
| Align Table (Markdown/LaTeX) | `Alt+T` |

> **Note: Word wrap vs. Break lines**
> **View / Document → Word wrap** (`Alt+Z`) is a display option: text appears wrapped on screen without modifying the file.
> **Edit → Format → Break long lines** physically inserts `\n` into the text; the file is modified. Use with care.

#### Formatting operations in detail

**Join lines**: merges all selected lines into a single line, joining them with a space. Empty lines are ignored. Operates on the selection or the entire document if there is no selection. Example: three lines `alpha`, `beta`, `gamma` become `alpha beta gamma`.

**Hard wrap (line break)**: inserts a newline character (`\n`) at the exact cursor position, pushing the text to the right onto the next line. Equivalent to pressing Enter, but accessible as a menu action (useful in macros).

**Break long lines at N columns**: opens a dialog asking for the target column width (default 80, min 20, max 500). Reflows the selected text (or the entire document) distributing words across lines so that none exceeds the specified width. Paragraphs separated by blank lines are preserved as separate blocks. This operation **physically modifies the file**, unlike "Word wrap".

**UPPERCASE**: converts all selected text to uppercase. Example: `Hello World` → `HELLO WORLD`. Has no effect without a selection.

**lowercase**: converts all selected text to lowercase. Example: `Hello World` → `hello world`.

**Title Case**: capitalizes the first letter of every word and lowercases the rest. Example: `hello beautiful world` → `Hello Beautiful World`.

**Invert case** (`Ctrl+Alt+U`): swaps uppercase and lowercase character by character in the selected text. Example: `Hello` → `hELLO`, `ALPHA beta` → `alpha BETA`. Particularly useful for correcting text accidentally typed with CAPS LOCK on.

**Toggle comment** (`Ctrl+E`): inspects the first selected line (or the current line) to automatically decide whether to comment or uncomment the entire selection:
- If the first line is already commented → removes the comment from all selected lines
- If the first line is not commented → adds a comment to all selected lines

The comment prefix depends on the current file's language:

| Language | Prefix |
|---|---|
| Python, Bash, Ruby, R | `#` |
| C, C++, Java, JavaScript, TypeScript | `//` |
| LaTeX | `%` |
| SQL, Lua, Haskell | `--` |
| VHDL | `--` |

Indentation is preserved: the comment is inserted after the leading whitespace, not at the absolute start of the line. Empty lines are skipped.

**Comment lines**: always adds the comment prefix to the selected lines, regardless of their current state. Unlike the toggle, it does not check whether lines are already commented.

**Uncomment lines**: removes the comment prefix from the selected lines (if present). Has no effect on lines that are not commented.

**Indent** (`Ctrl+Shift+I`): adds one indentation level to the current line. With a multi-line selection, indents all lines in the selection. The indentation width (tabs or spaces) follows the document settings (Document → Indentation type and Indentation width).

**Unindent** (`Ctrl+U`): removes one indentation level from the current line or all selected lines, respecting the configured tab width.

**Smart indentation**: adapts the current line's indentation to the surrounding code context. Useful for realigning a line after manually moving it. (This is the internal formatter behind **Text → Format Document**, `Alt+Z`-style menu entry `Alt+Shift+F`; it is distinct from the LSP formatter in the Build menu, `Ctrl+Alt+Shift+F`, and from external formatters in the Tools menu, `Ctrl+Alt+Shift+D/S`.)

**Remove trailing spaces**: scans every line of the document (or the selection) and removes all spaces and tabs at the end of the line, before the line terminator. Does not affect line content or leading indentation. This operation can also run automatically on save via the preference "Remove trailing spaces on save".

**Tabs to spaces**: converts every tab character (`\t`) to N spaces, where N is the tab width configured for the current document (shown in the status bar and adjustable from Document → Indentation width). Operates on the entire document.

**Spaces to tabs**: opens a dialog asking for the tab size to use. Converts groups of leading spaces on each line into tabs: only indentation spaces at the start of the line are converted; spaces in the middle of the text are left unchanged. Incomplete groups (e.g. 3 spaces with tab size 4) remain as spaces.

**Bold** (`Ctrl+B`): wraps the selected text in the appropriate markup for the current language:
- **Markdown**: `**selected text**`
- **LaTeX**: `\textbf{selected text}`

Without a selection, inserts empty delimiters (`****` or `\textbf{}`) and places the cursor inside, ready to type. Has no effect on other file types.

**Italic** (`Ctrl+I`): works like Bold but for italic:
- **Markdown**: `*text*`
- **LaTeX**: `\textit{text}`

**Strikethrough** (`Ctrl+Shift+X`): applies strikethrough formatting:
- **Markdown**: `~~text~~`
- **LaTeX**: `\sout{text}` (requires `\usepackage{ulem}` in the preamble)

**Wrap selection**: when you type a quote, bracket, or backtick with text selected, the selection is wrapped in the matching pair. Existing compatible delimiters are handled without creating duplicates.

**Wrap in Environment / HTML Tag** (`Alt+E`): asks for an environment name (LaTeX) or tag name (HTML). Based on the file type:
- **LaTeX** (and by default): generates `\begin{name}` ... `\end{name}` with the selected text indented by 4 spaces inside
- **HTML / Markdown**: generates `<name>` ... `</name>`

Without a selection, creates the empty environment and positions the cursor on the indented inner line, ready for typing. Example: typing `itemize` in a LaTeX file with text selected produces:
```latex
\begin{itemize}
    selected text
\end{itemize}
```

**Align Table** (`Alt+T`): aligns the columns of a selected table vertically by padding each cell with spaces to match the widest cell in its column. The separator is chosen automatically:
- **Markdown**: separator `|`; the separator row (`|---|---|`) is extended with dashes
- **LaTeX**: separator `&`; the row terminator `\\` is preserved
- **Generic files and plain text**: the separator is auto-detected by counting which of `|`, `&`, or `tab` appears most in the selected lines

You must select the table rows before activating this function. If no recognizable separator is found in generic text, a warning appears in the status bar.

### Auto-close Brackets
**Edit → Auto-close Brackets** (toggle): automatically closes `(`, `[`, `{`, `"`, `'` when you type them.

**Bracket pair colorization:** nested `()`, `[]` and `{}` are colored by nesting depth (five colors) in LaTeX and in code files; brackets inside strings and comments keep the lexer's color and do not alter the depth.

---

## 4. Find and Replace

### Command Palette (`Ctrl+Shift+P`)

Open it from **Search → Command list…**, **Tools → Command palette…**, **Help → Command palette…**, or with `Ctrl+Shift+P`. It shows the complete list of available commands (scrollable) and filters it as you type any word from the command name; navigate with `↑`/`↓`, press `Enter` to execute. Useful for accessing functions without memorizing shortcuts.

### Goto Anything (`Ctrl+Shift+G`)

Sublime Text-style quick navigation. Opens a palette that behaves differently based on the prefix typed:

| Prefix | Behavior |
|---|---|
| *(none)* | Fuzzy search among **open files** by name or path |
| `:42` | Jump to **line 42** in the current file |
| `@funcName` | Jump to **symbol** (def/class/function) in the current file |
| `>text` | Search among **commands** (like the Command Palette) |

Navigate with `↑`/`↓`, confirm with `Enter`, close with `Esc`. In code files the `@` list also includes the current file's Function List symbols (functions, methods, classes, structs, interfaces), so a symbol can be reached without opening the panel.

### Quick Search Bar (`Ctrl+F`) and Incremental Search (`Ctrl+Shift+F2`)

**View → Quick Search Bar** (`view/quick_search`, off by default) shows the single search field in the toolbar. **Search → Quick Search…** (`Ctrl+F`) shows the bar if it is hidden, focuses the field so you can type immediately, and does not reset an already-active search. **Search → Incremental Search** (`Ctrl+Shift+F2`, a checkable menu item) toggles the same search bar. There is no second floating search bar: quick search and incremental search share this one field.

The bar contains the query field, a `current / total` counter (or “none”, or “regex ✗” for an invalid pattern), the **Case** (`Aa`), **Regex** (`.*`) and **Word** (`\b`) toggles, `◀`/`▶` stepping (`F3`/`Shift+F3` also advance), and `✕`/`Esc` to close (which clears the editor highlights and returns focus to the editor). Typing searches the active document as you type: matches are highlighted in the editor, and the navigation jump lands on the last occurrence starting before the caret. In literal mode typographic quotes/dashes and accented forms are equivalent. A single-line selection is copied into the field when the bar opens. Results refresh after edits or tab switches; at most 10,000 matches are kept. (The prefixed `>`/`:`/`@` modes belong to **Goto Anything**, next paragraph.)

### Find and Replace Panel (`Ctrl+Shift+F` / `Ctrl+H`)

The Find/Replace UI is a dock panel with 4 tabs (“Find”, “Replace”, “Find and Replace in Directory”, “Find and Replace in Open Documents”), shared find/replace histories, and — via its header buttons — a **floating mode** (`find/floating`) with an optional **transparent** mode (`find/transparent_enabled`, `find/opacity` 20–100 %, default 70; the docked panel ignores transparency, and hovering the floating panel makes it opaque). At most 500 occurrence rows are shown per list. Like every dock panel it can be dragged to any area, tabbed with the others, detached into its own window, or switched to the in-window floating mode described above.

![The Find panel docked at the bottom, with one match found and listed](img/find-panel.png)

The same panel in floating mode, dragged over the editor (enable it with the **Floating** checkbox in its footer; **Transparent** makes it see-through when the pointer is outside):

![The Find panel in floating mode over the editor](img/find-floating.png)

#### Tab "Find"

**Available options:**

| Option | Effect |
|---|---|
| Case sensitive | Distinguishes `Foo` from `foo` |
| Smart case | Turns case sensitivity on only when the query contains at least one uppercase letter (`uno` also finds `Uno`, `Uno` finds only `Uno`) |
| Whole word | Finds only `hello` and not `helloworld` |
| Regular expression | Enables regex syntax (Rust `regex` engine, with a Python-compatibility layer — see [section 18](#18-regular-expressions-complete-reference)) |
| Wrap search | Restarts from beginning/end at document end |
| In selection | Searches only within selected text |
| Auto-refresh results | Recalculates the list when the document changes |

In literal mode (regular expressions off), typographic apostrophes, quotes and dashes are equivalent to their ASCII versions (`’`/`'`, `“”`/`"`, `–`/`-`), as are accented letters in composed or decomposed form. The same equivalence applies to "Find in Files", "Find in All Documents" and incremental search.

**Buttons:**

- **Find Next**: finds the next occurrence (`F3`)
- **Find Previous**: finds the previous occurrence (`Shift+F3`)
- **Mark all**: highlights all occurrences with an orange border
- **Count**: populates the list with all occurrences and shows the total

**Occurrence list:**
Populated automatically while typing (after 2 characters) and via the Count button. With **Auto-refresh results** enabled, it is recalculated after document changes (300 ms debounce). Double-click on a row jumps to the corresponding position in the document.

**Regex manual:**
Appears automatically when "Regular expression" is activated; see also [section 18](#18-regular-expressions-complete-reference).

#### Tab "Replace"

Same options as the Find tab, plus:

- **Replace**: replaces the selected occurrence and moves to the next
- **Replace all**: replaces all occurrences in the document

The **Auto-refresh results** option is also available here and updates the occurrence list after document changes.

In the "Replace with" field you can use `\1`, `\2`, ... to refer to regex capture groups.

#### Tab "Find in Files"

Search (and optionally replace) across all files in a directory, with extension filter and recursive option. Results show files and lines; double-click opens the file at the corresponding line.

The **Replace with** field enables two replacement modes:

- **↔ Replace in Files** — replaces all matches in every matching file (with a confirmation prompt before modifying files on disk). Files already open in the editor are updated automatically.
- **↻ Replace One by One** — opens each file and highlights every match in the editor; for each one you can choose **Replace**, **Skip**, **Replace All** (remaining without further prompts), or **Cancel**. Modified files are saved automatically when done.

#### Tab "Find in All Documents"

Search (and optionally replace) in all files open in tabs.

### Navigation

| Action | Shortcut |
|---|---|
| Go to line | `Ctrl+G` |
| Go to matching bracket | `Ctrl+]` |
| Search bar / incremental search (toggle) | `Ctrl+Shift+F2` |

The search bar above recomputes matches whenever the document fingerprint changes, so results always belong to the current text. **Search → Replace in Files…** is a separate menu entry (no shortcut) opening the directory replace flow; **Search → Find and Replace in Directory…** is `Ctrl+Alt+F` and **Find and Replace in Open Documents** is `Ctrl+Shift+H` (requires a document). Replace requires a writable document; Quick Search, Find, Find Next/Previous, Go to Line, Go to Match and the bookmark/mark items require a document.

---

## 5. Color Highlighting (Mark)

Accessible from the Search menu or with shortcuts:

| Entry | Color | Shortcut |
|---|---|---|
| Highlight in Red (Ctrl+1) | Red | `Ctrl+1` |
| Highlight in Green (Ctrl+2) | Green | `Ctrl+2` |
| Highlight in Blue (Ctrl+3) | Blue | `Ctrl+3` |
| Highlight in Orange (Ctrl+4) | Orange | `Ctrl+4` |
| Highlight in Purple (Ctrl+5) | Purple | `Ctrl+5` |
| Remove all marks (Ctrl+0) | — | `Ctrl+0` |

**How it works:**

- **With text selected**: highlights/removes the mark on the selected text (toggle)
- **Without selection**: marks all occurrences of the word under the cursor

Marks are independent: you can have red, green, and blue text simultaneously. Indicators draw a colored border **under** the text; text remains fully readable regardless of theme.

> `Ctrl+0` is shared with **View → Reset Zoom**. The dispatcher resolves it by context (the same ambiguity existed upstream): if marks exist and the editor has focus, it clears the marks; otherwise it resets the zoom.

### Smart Highlight (automatic)

After 600 ms from the last cursor movement, the word under the cursor is
automatically highlighted near the viewport with a light grey-blue box. The
scan is limited to the area around the visible region and to at most 500 results;
for documents over 200,000 characters it is disabled to avoid excessive cost.

It is separate from the 5 manual colors and does not interfere with them.

**Enable/disable:** **Search → Smart Highlight Word** (checkable item; the menu label used to read Automatic word highlight). The state is saved between sessions.

---

## 6. Bookmarks

Bookmarks mark lines of interest with a colored circle in the left margin of the editor.

| Action | Shortcut |
|---|---|
| Toggle bookmark on current line | `Ctrl+F2` |
| Toggle bookmark via click | Click on symbol margin |
| Next bookmark | `F2` |
| Previous bookmark | `Shift+F2` |
| Remove all bookmarks | Search menu |

Navigation is circular: from the last bookmark it goes back to the first and vice versa.
Bookmarks are saved in the session and restored when the file is reopened.

---

## 7. View

### Toolbar and Statusbar
**View → Toolbar** and **View → Status Bar**: show/hide.

### Editor Options

| Action | Shortcut |
|---|---|
| Line numbers | (nessuna) |
| Fold margin | (nessuna) |
| Show whitespace | (nessuna) |
| Show end of line (¶) | (nessuna) |
| Word wrap | `Alt+Z` |
| Minimap | (nessuna) |
| Typewriter scrolling | (nessuna) |
| Git Blame inline | (nessuna) |

> **Word wrap** is present both in **View** and **Document**: it is the same action; checking it in one menu updates the other automatically.

### Plain Text Mode (`Ctrl+Alt+N`)

**View → Plain Text Mode**: toggle per tab. When active, disables on the current tab:

- Syntax highlighting (lexer removed)
- Brace matching
- Smart highlight (word-under-cursor highlighting)
- Autocomplete

On deactivation, everything is restored to the file's original language. Each tab maintains its own independent state.

### Writing Mode: Distraction-Free (`F11`)

**View → Writing Mode**: hides everything except the editor and goes fullscreen:

- Toolbar hidden
- Status bar hidden
- Menu bar hidden
- All dock panels hidden
- Window in fullscreen mode

Press `F11` again to exit and restore the previous visibility of all elements. Ideal for focused writing sessions.

### Zoom

| Action | Shortcut |
|---|---|
| Zoom in | `Ctrl+=` |
| Zoom out | `Ctrl+-` |
| Reset zoom | `Ctrl+0` |

Also `Ctrl+Mouse wheel` directly in the editor.

### Minimap
The minimap is a strip drawn on the editor canvas (not a dock panel): enable it from **View → Minimap** (`editor/show_minimap`). Hovering it scrolls/jumps by line; with **View → Minimap: hover preview** (`editor/minimap_hover_preview`) resting the mouse on it for ~400 ms shows a floating excerpt of the code at that position. Enabling hover preview also turns the minimap on.

### Minimap: Hover Preview
When enabled (**View → Minimap: hover preview**, or in **Preferences → Editor**), holding the mouse still on the minimap for approximately 400 ms shows a floating popup with a preview of the code at that position.

### Typewriter Scrolling
**View → Typewriter scrolling**: when active, the cursor line is always kept vertically centered on screen. Useful for long writing sessions.

### Git Blame Inline
**View → Git Blame inline** (`editor/git_blame_inline`): shows, below the line where the cursor is positioned, the author, relative age ("3 days ago"), and commit message of the last git commit that touched that line. The status bar also shows the blame badge for the cursor line; its tooltip includes the commit hash and, when the repository has an `origin` remote (GitHub, GitLab, Gitea, Forgejo/Codeberg), clicking opens the commit page in the browser. Only works on files inside a git repository. The companion **View → Git Changes in Margin (gutter)** (`editor/git_gutter`, on by default) marks added/modified/deleted lines in the margin. Right-click a marked line to **stage**, **unstage** or **undo** just that block of changes: staging works on the file as saved, so save first; undoing happens in the editor, can be reverted with `Ctrl+Z` and reaches the disk when you save.

### Remaining View items

- **Customize Toolbar…**: choose which actions appear on the toolbar (`toolbar/items`).
- **Language Toolbar (LaTeX/Markdown)** (`Ctrl+Shift+L`, `view/lang_toolbar`): the contextual toolbar described below; off by default.
- **Breadcrumbs** (`editor/breadcrumbs`): a navigation bar above the editor showing the symbol path at the caret.
- **Current Section on Top** (**Preferences → Editor** or the command palette; `editor/sticky_scroll`, off by default): while scrolling, the headers that contain the visible text stay pinned at the top, up to five: headings in Markdown, `\part` … `\subparagraph` in LaTeX, enclosing blocks (class, function, loop, JSON key; found by indentation) in code. Click a pinned line to go there. Not available in plain text, Typst and documents over 64 MB.
- **Enlarge Panel** (`view` panel zoom): enlarges the active dock panel.
- **Dark Theme** (`theme/active` = the built-in "Dark" theme, `theme/follow_system` can follow the OS instead).
- **Side Panel** submenu: Show side panel plus one check per left tab — File (`Ctrl+Shift+E`), Structure, Plugins, Search in Files, Project, Include, Git, JSON/XML Structure (`Ctrl+Shift+J`), Hex Viewer, Web Search, AI Assistant, FTP/SFTP/SMB Navigator — and **Side panel on the right** to move the whole column.
- **Bottom Panel** submenu: Show bottom panel (`Ctrl+``) plus radio tabs Build, Terminal (`Ctrl+Shift+``), Clipboard, Data (CSV).
- **Show line endings** toggles end-of-line symbols; **Build & Terminal Panel** (`Ctrl+``) shows or hides the bottom Build/Terminal panel; **Show Whitespace** shows spaces and tabs.
- **Preview Panel** check and **Preview Position** submenu (Right / Bottom / Left radios, `view/preview_position`).
- **Function List** (`Ctrl+Alt+G`, left tab 1) and **Include List** (left tab 5) are also direct View checks; **Character Panel** and **Global LaTeX References** require a document (the latter a LaTeX one).

### Language Toolbar (`View → Language Toolbar`)

A context-sensitive toolbar that appears automatically when the open file is **Markdown** or **LaTeX**. It contains the most common formatting buttons for that format, using Lucide icons consistent with the main toolbar.

**Markdown** — buttons from left to right:

| Group | Buttons |
|---|---|
| Headings | H1, H2, H3 |
| Character formatting | Bold, Italic, Underline, Strikethrough |
| Blocks | Blockquote, Inline code, Code block |
| Lists | Bullet list, Numbered list, Task list, Horizontal rule (`---`) |
| Elements | Table, Link, Image |
| Document tools | TOC, Mermaid, Wikilink, Backlinks |
| Alignment | Left, Center, Right |

Additional Markdown tools insert or update a generated table of contents
(`<!-- TOC -->`), create `[[document]]` wikilinks, show backlinks for the
current document, and insert Mermaid templates. The **TOC**, **Mermaid**,
**Wikilink**, and **Backlinks** buttons are available in the contextual Markdown
toolbar; the Mermaid button also contains lightweight offline validation.
Dropping a local image onto a
Markdown document copies it into the `assets/` folder and inserts a relative
reference. Pasting a URL over selected text creates a Markdown link; pasting
an image URL without a selection creates `![](URL)` automatically.

All buttons operate on the current selection or insert a placeholder at the cursor. The toolbar updates automatically when a new file is opened or saved with the `.md` extension.

**LaTeX** — shows buttons for common environments (begin/end, align, equation, lists, tables, etc.) contextually.

The table of contents is also available from **Document → Insert/update Markdown
table of contents** or with `Ctrl+Shift+U`. Backlinks scan the project root when
a `.npqproj` project is open; otherwise they scan the current document folder.
The **Wikilink** button opens a Markdown file selector and inserts the relative
path automatically; if text is selected, it is used as the label
(`[[path|label]]`). Use `Ctrl+click` on a wikilink to open its target.

### Preview (`F12`)
Opens the Preview panel alongside the editor. Supports:

- **Markdown**: HTML rendering in background, does not block the editor during typing. Local images are shown for both Markdown syntax (`![alt](path.png)`) and raw HTML `<img src="..." alt="..." width="80%">` (relative paths resolve against the document folder; `width`/`height` accept percentages or pixels). LaTeX math and Mermaid diagrams (` ```mermaid ` blocks) are rendered when the corresponding Preview settings are on (**Preferences → Preview**: Mermaid rendering, `preview/mermaid`, off by default, applies to already-open previews immediately); documents over 600 lines are split into rendered parts with ◀ ▶ navigation.
- Wikilinks such as `[[document]]` are displayed in the preview as links using
  the document name (or the label after `|`); the `[[...]]` syntax remains
  unchanged in the source.
- **HTML**: direct preview in the integrated web widget
- **LaTeX**: navigable structure tree (sections, labels, figures, tables)
- **reStructuredText**: rendered when a converter (e.g. docutils/pandoc) is available; otherwise the Rust fallback is used
- **PDF**: self-contained Rust viewer (`preview/renderer`: internal `hayro` by default, or Poppler `pdftoppm` when that toggle is on), continuous scrolling (`preview/continuous`), page navigation, zoom, margin crop (`preview/crop_*`, including auto-crop to content), link clicks (external and internal destinations; `/PageLabels` is still missing), text selection/search, and SyncTeX. Cursor ↔ preview sync is `preview/sync_cursor`; when text is selected, forward SyncTeX (menu **SyncTeX: Show in PDF**) starts from the selection start instead of the caret; PDF-click → source is the reverse SyncTeX (`preview/sync_reverse`); an external viewer command (`zathura {PDF}`, empty = system default) can be set in Preferences → Preview.

The preview updates automatically with a configurable delay (default 500ms). It does not update when the panel is hidden (saves CPU). For Markdown, the type is also recalculated when an untitled document is saved with a `.md` extension.

The PDF viewer provides text search, selection and copy, keyboard navigation between results, and a magnifier.

### Hover Preview (mouse-over)

Holding the cursor still for half a second over certain elements, OxiPad shows a floating popup:

- **Images**: hover over `\includegraphics{...}`, `![...](...)`, or `<img src="...">` to see an image preview. Supports PNG, JPG, and also the first page of vector PDF files.
- **Math equations**: in LaTeX and Markdown files, hover over a formula (`$E=mc^2$`, `$$...$$`, `\[...\]`, `\begin{equation}...\end{equation}`) to see it rendered at high resolution on a dark background.

> PDF/image thumbnails use the built-in Rust PDF/image engines; equation rendering uses the built-in math preview (see [section 17](#17-latex-support)). No Python libraries are required.

---

## 8. Document

### Current Document Settings

- **Indentation type**: Tab or Spaces
- **Indentation width**: number of spaces
- **Auto-indent**: automatically re-indents the new line based on the previous one
- **Auto-indent on paste**: when pasting text with multiple lines (`Ctrl+V`), lines are re-aligned to the current context indentation. Can be disabled from the Document menu if not desired.
- **Read only**: blocks edits
- **Write BOM**: adds Byte Order Mark for UTF-8/UTF-16
- **Word wrap** (`Alt+Z`): wraps text on screen without modifying the file
- **Spell Check (`F4`)** and **Spelling Review…** (`Shift+F4`): activates red wavy underlines for misspelled words, rechecked automatically in the background shortly after edits or tab switches (including in untitled documents), or walks through them one by one. Right-clicking a highlighted word shows up to 8 correction suggestions, "Add to dictionary", and "Ignore all". Ignores all-caps acronyms and words shorter than 3 characters. Code documents (C/C++, Go, Rust, TypeScript, JavaScript, Python, …) are skipped so identifiers are never underlined as spelling errors; the check applies to prose (LaTeX, Markdown, plain text, Typst and reStructuredText).
- **Dictionary Language**: Document submenu that selects the spell checker language independently of the interface language. Only dictionaries actually installed are listed (Hunspell `.aff`/`.dic` files in the `hunspell` folder of the data directory are scanned); with none installed, the historical six codes (it/en/de/fr/es/pl) are offered as fallback. The choice is saved (`spellcheck/language`, `spellcheck/user_words`).
- **Spell engine**: if Hunspell with the language dictionary is installed, OxiPad uses it automatically and recognises inflected forms too; otherwise it falls back to its built-in word list. In LaTeX documents, commands, environments, options, paths and math blocks are ignored.
- **Smart typography**: automatically converts "raw" characters to their proper typographic equivalents: `"..."` → `"..."`, `'...'` → `'...'`, `--` → `—`, `...` → `…`. Does not activate inside code blocks. Toggle from **Document → Smart typography** or from **Preferences → Editor → Writing**.
- **Paragraph focus**: dims all text outside the current paragraph (delimited by blank lines) to aid concentration. The dim color adapts to light/dark themes automatically. Toggle from **Document → Paragraph focus**. Updates in real time while typing and when switching tabs.
- **Toggle task (`Ctrl+Alt+L`)**: on a Markdown task list line (`- [ ] text`, `- [x] text` or `- [X] text`), toggles between completed and not completed. Works with `-`, `*`, `+` and ordered list markers (`1.`, `1)`), with extra spacing between the marker and the checkbox, and inside blockquotes. (Note: `Ctrl+Shift+L` is the Language Toolbar toggle in View.)
- **Tail mode**: automatically follows the end of the file as new lines arrive, useful for logs and command output.

### File Type (Syntax Highlighting)

**Document → Set File Type**: manually select the highlighting language. OxiPad automatically detects the type from the file extension and shebang (`#!/usr/bin/env python3`).

The **Automatic** entry (at the top of the menu) re-runs automatic detection based on file extension, special filename (Makefile, Dockerfile, .gitignore...) and content (shebang, `<?xml`, `\\documentclass`, etc.).

The selectable file types (in menu order) are: Bash/Shell, C#, C/C++, CMake, CSS, Dart, Diff, Elixir, Go, HTML, Haskell, INI/Config, JSON, Java, JavaScript, Julia, Kotlin, LaTeX, Lua, Makefile, Markdown, PHP, Python, R, Ruby, Rust, SQL, Scala, Swift, TOML, Plain Text, TypeScript, XML, YAML, reStructuredText — plus OxiPad-only entries (Typst and the user-defined languages below) appended in name order. All highlighting is done by the built-in Rust lexers with code folding where the grammar supports it; compiled lexers are shared between documents of the same language.

The submenu also offers **Next Language** (cycle to the next type) and the user-language entries described in [section 31](#31-user-defined-languages-hex-editor-crash-recovery).

### Encoding

**Document → Set Encoding**: changes the encoding for the next save. Supported encodings (menu order): UTF-8, UTF-8 BOM, UTF-16 LE, UTF-16 BE, ISO-8859-1 (Latin-1), ISO-8859-15, Windows-1252, GB2312, GBK, Big5, KOI8-R, ASCII.

### Line Endings

**Document → Set Line Endings**: LF (Unix), CRLF (Windows), CR (Mac). You can also convert the current document's line endings to the new mode.

### Document Operations

| Action | Effect |
|---|---|
| Clone document | Opens a copy of the file in a new tab |
| Remove trailing spaces | Removes trailing spaces from every line |
| Tabs to Spaces | Converts tabs to spaces |
| Spaces to Tabs | Converts space groups to tabs |
| Fold all | Closes all foldable blocks |
| Expand all | Opens all foldable blocks |
| Remove markers | Clears all colour marks (section 5) |
| Remove error indicators | Clears build/error squiggles from the document |
| Word count / Word frequency… | See section 3 |
| Writing goal… | Set a target word count for the document |
| Insert/update Markdown table of contents (`Ctrl+Shift+U`) | Inserts or refreshes the generated TOC |
| Insert Markdown wikilink | Opens a Markdown file selector and inserts `[[path]]` (or `[[path\|label]]` for a selection) |
| Show Markdown backlinks | Lists documents linking to the current one |

---

## 9. Tools

### Preferences (`Ctrl+Alt+P`)
Opens the configuration dialog; see [section 15](#15-preferences).

### Build / Compile
Runs the command associated with the current file type and shows output in the "Build Output" panel.

| Action | Shortcut |
|---|---|
| Compile | `F6` |
| Run | `F5` |
| Build | `F7` |
| Stop build | Stop button in panel |
| Build Profiles | `F8` |

#### Build Profiles and Variables

Build profiles are configured from **Build → Build Profiles** (`F8`). 17 built-in profiles are provided (Python, Python uv, C (gcc), C++ (g++), CMake, LaTeX pdflatex/xelatex/lualatex/tectonic/arara, Make, Bash, JavaScript (node), TypeScript (tsx), TypeScript (tsc), Rust (cargo), Go) and you can create unlimited custom profiles. Project-specific profiles are loaded from `.notepadpq-build.json` in the project directory. Each profile associates a file extension with one or more commands (Compile, Run, Build). Code builds run from the detected project root (nearest ancestor with `Cargo.toml`, `go.mod`, `package.json`, `tsconfig.json`, `CMakeLists.txt`, `Makefile`, `pyproject.toml` or `.git`), while `${DIR}` remains the directory of the file. Compiler diagnostics with `file:line:column` (C/C++, Go, Rust, TypeScript, JavaScript, Make) capture the column too, so clicking an error jumps to the exact position.

The following variables are available in commands, accepted in both `${VAR}` and `$(VAR)` form:

| Variable | Description | Example |
|---|---|---|
| `${FILE}` | Full file path | `/home/user/doc/thesis.tex` |
| `${DIR}` | Directory containing the file | `/home/user/doc` |
| `${FILENAME}` | File name with extension | `thesis.tex` |
| `${BASENAME}` | File name without extension | `thesis` |
| `${BASEFILE}` | Full path without extension | `/home/user/doc/thesis` |
| `${EXT}` | File extension with dot | `.tex` |
| `${LINE}` | Current cursor line | `42` |
| `${COL}` | Current cursor column | `7` |
| `${OUTDIR}` | Build artifact directory | `/home/user/doc/build` |
| `${ROOT}` | LaTeX project root file | `/home/user/doc/main.tex` |

#### New Advanced Features

**Environment Variables per Profile**: define custom environment variables in the profile dialog (one `KEY=value` per line). Useful for `PATH`, `VIRTUAL_ENV`, `JAVA_HOME`, etc.

**Pre/Post Build Hooks**: commands executed before and after the main build (e.g. `source venv/bin/activate` before, `./cleanup.sh` after).

**Multi-step Pipeline**: define sequential build steps in the Pipeline section of the profile dialog. Format: `name | command | stop_on_error`. A progress bar shows the current step.

**Interactive Mode (PTY)**: the `PTY` toggle in the toolbar enables interactive process support. An input field appears below the build log for sending text to the running process (`npm init`, `ssh`, Python REPL).

**Build on Save**: enable in the Build menu or Preferences to automatically run the build command when saving a file.

**Unified Errors**: merge LSP diagnostics with build errors in a single sortable error list. Toggle from the Build menu.

**Live Regex Test**: when editing the error regex in the profile dialog, matches are shown instantly against sample output with file and line number preview.

**Project-level Config**: place a `.notepadpq-build.json` file in your project root with shared profiles and tasks. Automatically loaded when opening files in that directory tree.

**Multi-file LaTeX context**: OxiPad resolves `% !TEX root`, `.latexmkrc`, `main.tex`, and included files. The resolved root is used consistently for build, PDF, logs, and SyncTeX. Profiles can define `output_directory` and `bib_backend` (`auto`, `bibtex`, `biber`, `none`).

**RAM disk compilation**: in the profile dialog, the **Compile on RAM disk (tmpfs)** checkbox redirects the build under `$XDG_RUNTIME_DIR` (typically `/run/user/<uid>` on Linux with systemd/logind), reducing disk I/O during compilation. On success, `.pdf` and `.synctex.gz` are automatically copied back to the configured `output_directory` (or next to the `.tex` file if empty), so the preview, SyncTeX, and external tools keep finding them in the usual place. If `XDG_RUNTIME_DIR` isn't available (Windows, sessions without systemd/logind) the build proceeds normally in the regular directory, with a notice in the output panel.

**Build while editing**: the Build menu option starts a LaTeX build after a configurable pause while typing. Debouncing prevents duplicate processes and the option is disabled by default.

**Build timeout**: in **Preferences → Build**, set the maximum time for a build. The default is 300 seconds; set it to `0` to disable the timeout. It also applies to interactive PTY builds and pipeline steps. PTY output remains responsive even when a line has no trailing newline.

**Concurrent Builds**: run a build in the main panel and a task in the Task tab simultaneously — each has its own independent worker.

**LaTeX Draft Mode**: enable Draft Mode from the Build menu to add `-draftmode` to `pdflatex`, `xelatex`, or `lualatex` commands. This checks the document without producing a PDF.

**Auxiliary-file cleanup**: auxiliary LaTeX files can be removed before and/or after compilation. The **Keep SyncTeX** option preserves `.synctex.gz`, so editor cursor ↔ PDF synchronization remains available.

**Automatic recovery from corrupt auxiliary files**: when compilation fails with an error attributable to a `.aux`, `.toc`, `.lot`, `.lof`, or `.out` file (for example `Missing \begin{document}` or `Extra }`), OxiPad deletes only those files and retries compilation once, leaving `.bbl`, `.bcf`, and index files untouched. The feature is enabled by default and can be turned off from the **Build** menu. The automatic retry is limited to one per build, so a genuine source error cannot cause a loop.

**Error navigation**: after a build with errors, use `Alt+↑` and `Alt+↓`, or the ▲/▼ buttons in the panel, to move to the previous or next error.

**Complete Build menu.** Run (`F5`), Compile (`F6`), Build (`F7`), Compile and Show (**Build & View**), Stop (only while running), Build Profiles… (`F8`), Next/Previous Error (`Alt+↓`/`Alt+↑`, only when diagnostics exist), then the checkable toggles: Clean LaTeX auxiliary files before/after compiling, Keep the .synctex.gz file, Clean auxiliary files now (action), ⚡ Draft Mode (no PDF produced), Run LaTeX auxiliary tools automatically, Auto-clean stale LaTeX auxiliary files and retry, Build on Save, Build while Editing, Build when Project Files Change, Unified Errors (LSP + Build). Below them: the LSP entries (Go to Definition `Ctrl+F12`, Show References `Shift+F12`, Rename Symbol `Shift+F6`, Format Document (LSP) `Ctrl+Alt+Shift+F`, Show Diagnostics; see [section 20](#20-lsp-language-server-protocol)), followed by three grouped submenus: **Navigazione LSP** (Call Hierarchy, Type Definition, Implementation), **Test** (**Esegui test al cursore**, **Esegui tutti i test**: detect and run Rust `cargo test`, Go `go test`, Python `pytest`, JS/TS `npm test` and C/C++ `ctest` tasks in the Build panel's Task tab) and **Debug** (**Avvia debug** `Ctrl+F5`, **Continua debug**, **Stop debug** `Shift+F5`; **Passo** `F10` while a debug session is active (otherwise `F10` opens the menu bar), **Entra**, **Esci dalla funzione**; **Attiva/disattiva breakpoint** `Ctrl+F9`, **Breakpoint condizionale…**, **Logpoint…**, **Rimuovi tutti i breakpoint**; DAP debugger in the Debug tab of the Build panel), then **Project Tasks…** and the **Active Profile:** submenu (**Automatic (by extension)** plus one radio per configured profile — builds always resolve the profile afresh), **SyncTeX: Show in PDF** (LaTeX documents only), LSP Completion (`Ctrl+Space`), LSP Hover Info and LSP Code Actions (`Ctrl+.`).

Example: LaTeX compilation with pdflatex:
```
pdflatex -interaction=nonstopmode -synctex=1 ${FILE}
```

Example: conversion with pandoc:
```
pandoc ${FILE} -o ${BASEFILE}.pdf
```

Example: script using directory and base name:
```
cd ${DIR} && python ${FILENAME}
```

Output appears in the bottom panel in real time. Errors are clickable; a click brings the cursor to the corresponding line in the source file.

### Macros

Macros record **actions**, not raw keystrokes (Tools menu):

| Action | Function |
|---|---|
| Record Macro / Stop Recording | Records menu commands (from menu, toolbar, palette or shortcut), Find/Replace with all their options, and the keys typed in the editor |
| Run Macro | Runs the macro once |
| Run Macro N Times… | Runs the macro N times (1–100) |
| Save Macro… / Load Macro… | `.json` file in the `macros/` folder of the configuration |
| Run Macro to End of File | Repeats the macro while the caret moves forward, until it reaches the end of the file; a search that finds nothing ends the run normally |
| Run Rhai Script… | Runs a `.rhai` script (see below) |
| Saved Macros › … | Every `.json` macro and `.rhai` script in `macros/`. They are real menu items: they appear in the command palette and can be given a shortcut in the shortcut editor |

A macro file is readable and editable by hand:

```json
{"name": "close-todos", "actions": [
  {"command": "Modifica › Seleziona tutto"},
  {"find": {"op": "replace_all", "query": "TODO", "replace": "DONE"}},
  {"key": "end", "ctrl": true},
  {"key": "text:fine"}
]}
```

- `command` is the **Italian** menu path (the same key used for custom
  shortcuts), so a macro works whatever the interface language.
- `find.op` is `next`, `previous`, `replace` or `replace_all`; the options
  `regex`, `case`, `whole`, `in_selection` default to false and `wrap` to
  true.
- `key` uses the names `text:<chars>`, `enter`, `tab`, `backspace`,
  `delete`, `left`, `right`, `up`, `down`, `home`, `end`, `pageup`,
  `pagedown`, `insert`, `escape`, with `shift`/`ctrl` flags.
- Macros saved by older versions (keys only) load unchanged.

Replay stops at the first step that fails (unknown command, command not
available, text not found) and the status bar names the step. Copy/Cut
inside a macro feed a later Paste of the same macro; otherwise Paste uses
the system clipboard. Undo works step by step: there is no single undo
group for a whole macro yet.

**Rhai scripts.** [Rhai](https://rhai.rs) is a small scripting language
embedded in OxiPad; scripts cannot touch files or the network. Functions
(lines count from 1):

| Function | Effect |
|---|---|
| `text()`, `selected_text()` | Whole document / selection |
| `insert(s)` | Replaces the selection with `s` (one undo step) |
| `set_text(s)` | Replaces the whole document |
| `line_count()`, `line(n)`, `current_line()`, `goto_line(n)` | Lines |
| `select_all()`, `eof()`, `path()` | Selection, end of file, file path |
| `command("Modifica › Duplica riga")` | Runs a menu command (Italian path) |
| `key("ctrl+shift+end")` | Sends a key to the editor |
| `find(q)`, `find_regex(q)` | Selects the next match; returns `true`/`false` |
| `replace_all(q, r)`, `replace_all_regex(q, r)` | Replaces everywhere; returns the count |
| `status(s)`, `print(s)` | Message in the status bar |

```rhai
// Number every line: "1. ", "2. ", ...
for i in 1..=line_count() {
    goto_line(i);
    insert(`${i}. `);
}
status(`${line_count()} lines numbered`);
```

While a script runs the interface waits for it. A script is stopped
after 10 seconds or 50 million operations (an endless loop stops in
about 3 seconds on an Intel N97).

### Other Tools

| Tool | Function |
|---|---|
| **Color Translator** | Select a color and view: HTML/CSS name, `#HEX` upper/lower, `rgb(r,g,b)`, `rgb(r%,g%,b%)`, `hsl(h,s%,l%)`; Insert and Copy buttons for each format. **Take from screen…** waits for a click anywhere on the desktop and reads the colour of that pixel directly (no screenshot preview; right-click cancels; global picking requires X11) |
| **Lorem Ipsum** | Generate placeholder text with options: number of paragraphs, sentences per paragraph, separator, classic first paragraph; preview and insert into document |
| **Regex Tester** | Interactive dialog to test regular expressions on sample text |
| **Numeric Converter** | Conversion between decimal, hexadecimal, binary, octal |
| **Column Statistics** | Statistical analysis of numeric values in the current column |
| **Shortcut Editor** | Customize keyboard shortcuts |
| **Named Sessions** | Save and restore groups of files as named sessions |
| **Compare Files…** | Open the two-file comparison (also `F9`, see Plugins) |
| **Convert Text…** | Case/encoding/line-ending conversions on the selection or document |
| **Reload Configuration** | Re-reads the settings file from disk |
| **Open Terminal Here** | Opens the terminal panel in the current file's directory |
| **Format Document / Format Selection** (`Ctrl+Alt+Shift+D` / `Ctrl+Alt+Shift+S`) | Run the configured external formatter (Tools → **Formatter Preferences…**); distinct from Text → Format Document and from the LSP formatter |
| **Encrypt Selected Text… / Decrypt Selected Text…** (`Ctrl+Shift+E` / `Ctrl+Shift+W`) | AES-256-GCM (default), ChaCha20-Poly1305, or AES-256-CBC-HMAC-SHA512 (slower, Encrypt-then-MAC with separate keys); the algorithm is chosen per operation in the dialog (the last choice is saved in `crypto/algorithm` as default). This is a native OxiPad feature, no longer a plugin |
| **Open Settings (file)…** | Opens the TOML settings file itself in the editor |

### Line Operations (Tools → Line Operations)

Advanced operations on document lines. Applied to the selection (if present) or the entire document.

**Sorting:**

| Entry | Effect |
|---|---|
| Sort A→Z | Ascending lexicographic order (case-sensitive) |
| Sort Z→A | Descending lexicographic order |
| Sort by length (↑) | Shorter lines first |
| Sort by length (↓) | Longer lines first |
| Sort randomly | Random permutation of lines |

**Duplicates:**

| Entry | Effect |
|---|---|
| Remove duplicates (sorted) | Removes duplicate lines after sorting; the result is sorted |
| Remove duplicates (original order) | Keeps the first occurrence of each line and removes subsequent ones, preserving original order |
| Remove unique lines | Keeps only lines that appear more than once (removes singletons) |
| Keep only unique lines | Keeps only lines that appear exactly once (removes duplicates) |

**Blank lines:**

| Entry | Effect |
|---|---|
| Remove empty lines | Deletes lines that contain no characters at all |
| Remove whitespace-only lines | Deletes lines composed entirely of spaces and/or tabs |

**Other:**

| Entry | Effect |
|---|---|
| Remove every N-th line | Opens a dialog asking for N, then deletes lines 1, 1+N, 1+2N, ... (useful for tabular data with periodic header rows) |

---

## 10. Plugins

OxiPad has two plugin kinds. **Built-in Rust plugins** (in the `oxi-plugin` crate) are: Text Tools, Git, Hex Viewer, Compare & Merge, Code Formatter, REST Client, Web Search, LanguageTool, Spreadsheet, AI Assistant, Database, FTP/SFTP/SMB Navigator, Rich Text (conversions), Advanced Search — plus two built-in panels that are not registry plugins: Clipboard History and the PDF Viewer. Their commands appear under **Plugins → …** (Clipboard History `Ctrl+Alt+V`, Compare & Merge `F9`, Advanced Search `Ctrl+Alt+F`, AI Assistant `Ctrl+Alt+A`, REST Client `Ctrl+Alt+R`, Hex Viewer `Ctrl+Alt+H`), in upstream order; plugins disabled in the Plugin Manager (`plugin/disabled`) are hidden. Generic plugin commands need a document open.

**Encrypt/Decrypt** is a native OxiPad feature (not a plugin): **Tools → Encrypt/Decrypt** (`Ctrl+Shift+E` / `Ctrl+Shift+W`) supports **AES-256-GCM**, **ChaCha20-Poly1305**, and **AES-256-CBC-HMAC-SHA512** (slower, standard Encrypt-then-MAC with separate 256-bit encryption and MAC keys, random IV, HMAC-SHA512). The algorithm is chosen in the dialog for each operation; the last choice is saved in `crypto/algorithm` as the default for the next dialog. The authenticated CBC-HMAC envelope uses `NPQ1:CBC512:` and the same 600,000-iteration PBKDF2-HMAC-SHA256 key derivation.

**External signed WASM plugins** are managed from **Plugins → Plugin Manager…** (*Installed* and *Catalog* tabs). The catalog is a signed `index.json` at `plugin/catalog_url` (default: `https://raw.githubusercontent.com/buzzqw/OxiPad/master/catalog/index.json`, i.e. the `catalog/` folder of this repository); install/update/uninstall verify the index signature (Ed25519), per-file size and SHA-256, the plugin signature and id/version match, and replace files atomically. `file://` catalogs work for local testing. **Honest state:** the repository is public, but no signed catalog is published yet (`catalog/` currently contains only an unsigned placeholder `index.json`) and builds without the official signing key refuse catalog installs — both are shown in the dialog. Maintainers build/sign a catalog with `oxipad-plugin-sign catalog`. The sample plugin in `samples/hello-plugin/` shows the manifest format.

Other Plugin menu entries that open panels or dialogs are **New connection…**, **Saved connections…** and **Manage drivers…** (Database), **FTP/SFTP/SMB Browser**, **Web Search Settings…** and **Open PDF** (PDF Viewer).

Plugin command entries exposed in the Plugins submenus:

| Command | Function |
|---|---|
| Local LanguageTool | Submenu with the LanguageTool grammar-check commands |
| Enable LanguageTool check | Toggles LanguageTool grammar checking |
| Check current document | Checks the active document with LanguageTool |
| Settings... | Opens the LanguageTool settings |
| Format (configured command) | Runs the configured formatter command |
| Format with rustfmt | Runs rustfmt on the selection or document |
| Format with black | Runs black on the selection or document |
| Format with ruff | Runs ruff on the selection or document |
| Format with prettier | Runs prettier on the selection or document |
| Format with gofmt | Runs gofmt on the selection or document |
| Format with clang-format | Runs clang-format on the selection or document |
| Format with shfmt | Runs shfmt on the selection or document |
| Format LaTeX with latexindent | Formats the LaTeX selection or document with latexindent |
| Table preview | Previews the sheet as a table |
| Open spreadsheet… | Opens a CSV/XLSX/XLS/ODS file in a spreadsheet tab |
| New spreadsheet… | Creates an empty spreadsheet |
| Convert to CSV | Converts the sheet to CSV |
| Convert to JSON | Converts the sheet to JSON |
| Convert to TSV | Converts the sheet to TSV |
| Convert to Markdown table | Converts the sheet to a Markdown table |
| Convert to LaTeX tabularx | Converts the sheet to a LaTeX `tabularx` |
| Sort by column | Sorts the sheet by the selected column |
| Evaluate formulas (=…) | Evaluates formulas in the sheet |
| Document blame | Shows per-line Git blame |
| Current branch | Shows the current Git branch |
| Local configuration | Shows `git config --local` |
| Uncommitted diff | Shows the diff of uncommitted changes |
| Staged diff | Shows the diff of staged changes |
| Git Panel | Opens the Git panel |
| Repository status | Shows the repository status |
| All branches | Lists all Git branches |
| Recent commits | Shows recent commits |
| HTML → text | Converts HTML to plain text |
| Markdown → text | Converts Markdown to plain text |
| RTF → text | Converts RTF to plain text |
| Text → HTML | Converts plain text to HTML |

| Plugin | Shortcut | Function |
|---|---|---|
| **Clipboard History** | `Ctrl+Alt+V` | Clipboard history with ability to paste previous items |
| **Code Formatter** | `Ctrl+Alt+Shift+D` / `Ctrl+Alt+Shift+S` | Format the document or selection through the available formatter |
| **Compare & Merge** | `F9` | Editable two- or three-way comparison with syntax highlighting and synchronized scrolling |
| **Database** | — | SQL client for SQLite, PostgreSQL, MySQL with AI query generation |
| **FTP Browser** | — | Browse and edit files on FTP servers |
| **Rich Text** | — | Built-in conversions on the selection/document: Markdown → HTML, Markdown → plain text, HTML → text, plain text → HTML, RTF → text (see [section 23](#23-rich-text-editor)) |
| **Spreadsheet** | — | Full editor for CSV, XLSX, XLS, ODS (see [section 22](#22-spreadsheet)) |
| **Git Integration** | — | Full Git panel (see below) |
| **Hex Viewer** | `Ctrl+Alt+H` | View the current file in hexadecimal format |
| **PDF Viewer** | — | View PDF files in a dedicated tab |
| **REST Client** | `Ctrl+Alt+R` | HTTP request editor with wizard, collections and variable environments |
| **Advanced search** | `Ctrl+Alt+F` | Advanced search and replace in the document: TEXT/REGEXP/LIKE modes, result queue, inline filter, replacement (see [section 24](#24-advanced-search)) |
| **AI Assistant** | `Ctrl+Alt+A` | Integrated AI assistant in a dock panel |
| **Terminal** (bottom panel tab) | `Ctrl+Shift+`` | Persistent PTY shell with a real VT emulator (`alacritty_terminal`) as a bottom-panel tab (see [section 25](#25-terminal)) |
| **Web Search** | — | Web and Wikipedia search on selected text from the context menu |

### REST Client

The REST Client plugin provides an HTTP request editor with a guided wizard, cURL import, persistent collections (`.http`), and environments with `{{VAR}}` variables.

- HTTP methods, parameters, headers, and JSON/XML/form-data/multipart bodies with file uploads.
- No auth, Bearer, Basic, API Key, and OAuth 2.0 authentication with automatic token requests.
- Configurable timeout, SSL verification, and redirect handling; Stop cancels in-progress requests.
- **Pre-request** scripts prepare variables, while post-response tests use `pm.test(...)`, status, headers, JSON, text, and elapsed time.
- **Collection Runner**: select requests, environment, and delay; run them sequentially and stop the run when needed.
- Generate cURL, Python, and JavaScript snippets from the current request.

### Compare & Merge

Comparison supports inline editing in both panels, syntax highlighting, character-level diffs, difference navigation, undo, and synchronized scrolling. When three versions are available, use the three-way comparison/merge with a common base.

### Git Plugin: Details

The Git panel (`Plugins → Git Panel`) updates automatically on tab change and detects the repository from the path of the open file. It is laid out as a tool window: the header and quick actions stay on top, the 5 tabs (`Status`, `Log`, `Diff`, `Branch`, `Config`) sit immediately below them and above the content, and the operations log at the bottom can be collapsed/expanded with the **▾ Log** / **▸ Log** button. While a Git operation is running, a busy line is shown and the actions are disabled until it finishes.

**Status**: changes grouped in three sections with counts — **Staged changes**, **Changes**, **Untracked** — each row showing a colored IDE-style badge (M=yellow, A=green, D=red, R=blue, ?=grey, !=conflict). Right-click for: `git add`, `git reset HEAD`, `git checkout --`, show diff, open in editor, open on GitHub/GitLab, discard changes…

**Log**: last 60 commits with hash, date, author, message. Filterable by branch. Right-click for: show full diff, copy SHA, checkout, cherry-pick.

**Diff**: color-coded diff (green=added, red=removed, blue=hunk header) of the current file or the entire repo, with staged option. The header **↻** reloads repository status on demand and becomes **■** while a scan is running to cancel it. **☐ Affiancato / ☑ Affiancato** switches to a two-column side-by-side view (left: before, right: after); with a file selected, **Apri confronto** opens the editable side-by-side comparison (Compare & Merge) between `HEAD` and the working file.

**Branch** (IntelliJ-style): a search box filters the list, which is split into **Local** and **Remote** sections. Each row shows the branch name, the tracked upstream, ahead/behind counters (`↑2 ↓1`), a `✕ remote missing` marker when the upstream has been deleted, and the last commit with its age. Double-click checks the branch out (a remote branch creates a local tracking branch). The `⋯` button appears on the hovered row (and on the current branch) or right-click opens the actions: *Checkout*, *New branch from here…*, *Merge into current branch*, *Rebase current branch onto this one*, *Rename…*, *Delete* and *Delete (force)* (local branches only; the current branch cannot be deleted). Deleting a branch asks for confirmation (a stronger warning for *Delete (force)*). **New branch** and **Fetch** are above the list. Checkout and new branches refuse to run on a dirty working tree.

**Conflicts and unfinished merges/rebases.** While a merge or rebase is unfinished, an orange banner appears in every tab with **Continue** (commits the merge or runs `rebase --continue`) and **Abort**; aborting asks for confirmation. In the Status tab each conflicted file has a **Resolve…** button (or double-click) that opens the conflict resolver: every conflict block is shown side by side (*Mine* in green, *Theirs* in blue) with **Keep mine**, **Keep theirs** and **Both**, plus **All mine** / **All theirs**, **Open in editor** and **Ask AI**. When no block is left, **Save and mark resolved** writes the file and stages it. Conflicts without markers (e.g. delete/modify) are reported in the log: use Stage or *Discard changes*.

**Tooltips.** Every button of the Git panel (header, actions, tabs, log, file rows, conflict resolver) shows a short explanation of what it does after you hover over it for a moment.

**Ask AI.** When a Git operation fails, or a merge/rebase is pending, the banner shows **✨ Ask AI**. It opens the AI Assistant with the message already written — the error, the repository overview (branch and upstream, remotes, last commits, local commits not yet published), the last Git log lines, the repository status, the conflict blocks (up to 4 files and about 5000 characters) and the files involved — those named in the error, the file selected in the panel and the one open in the editor (diff plus content, truncated) — asking for the cause, the exact git commands to fix it and, for conflicts, the merged version of each block. Nothing is sent until you press **Send**. The **Log** pane at the bottom of the panel is selectable: select text with the mouse and copy it with Ctrl+C. The **📋 Copia** button next to *▾ Log* copies the whole log.

**AI and Git commands.** In a chat started with **✨ Ask AI**, the assistant can propose git commands in ```git blocks. Read-only commands (`status`, `log`, `show`, `diff`, `ls-files`, `branch -a`, `config --get`…) run immediately in the repository and their output is sent back to the AI (up to 5 automatic rounds per message). Commands that change the repository (`add`, `commit`, `checkout`, `merge`, `rebase`, `reset`, `push`, `stash`…) are listed above the message box with **▶ Esegui** / **✕**: nothing runs until you press Run; non-destructive commands also offer **Sempre** (approve that subcommand for the rest of the session), and each pending command shows a short status/diff preview; risky ones (force, `--hard`, `clean`, `restore`, `rm`, `rebase`, `push`…) are marked ⚠ and can never be approved with Sempre. After running, the command appears in the Git log, the panel refreshes and the output is written in the message box for you to send. Commands are run directly (no shell); global options (`-c`, `-C`, `--git-dir`), pipes, interactive modes and unknown subcommands are refused.

**Config**: current name and email, complete `git config --local`, button for the credentials dialog.

**Quick actions** (top bar): Pull (with `--rebase` option), Push (with `--force-with-lease` option), Commit (dialog with file selection and amend option), Stash, Fetch.

**Credential configuration** (`Plugins → Git: Configure user & token` or Config tab):

- Local (for current repo) and global Git name and email
- GitHub token: saved in keyring or `~/.config/oxipad/git_tokens.json`
- GitLab token: with self-hosted URL support

With tokens configured, you can create Pull Requests (GitHub) and Merge Requests (GitLab) directly from the panel. Requires `PyGithub` and/or `python-gitlab` (installed by the setup script).

---

## 11. Side and Bottom Panels

All panels dock to any of the four areas (left/right/top/bottom) and can be tabbed with each other: drag a panel title (or tab) to an edge/centre drop target — the drag is transacted, with snapshot cancel via `Esc`/right-click — or use the ▲▼◀▶ buttons in the panel header. The layout persists in the session. Every panel can also be **detached into its own OS window** ("Detach into window" in the header/tab context menu): the detached window shows only that panel — handy on a second monitor — and its header button (or closing the window) puts the panel back where it was. Every panel can also **float inside the main window**: drag its tab/title into the middle of the editor and release (or choose **Floating** in the header/tab context menu). The floating panel is dragged by its whole header; dragging it towards an edge lights the magnetic drop strip and docks it into that area on release (full height left/right, full width top/bottom); **Return to dock** in its header puts it back. Positions persist in `view/floating_panels` (detached windows in `view/detached_panels`); floating and detached are mutually exclusive. The Find panel uses its own floating mode (`find/floating`, section 4); the `Ctrl+F` quick/incremental search bar lives in the main toolbar (section 4). The left column holds 12 tabs (File, Structure, Plugins, Search in Files, Project, Include, Git, JSON/XML Structure, Hex Viewer, Web Search, AI Assistant, FTP/SFTP/SMB Navigator); the bottom panel holds Build, Terminal, Clipboard and Data (CSV). The bottom area is placed under the editor only, while left and right areas run the full height of the central row, so a side Preview panel extends down to the bottom edge. Clickable rows in panels and forms (search results, occurrences, references, history, file/project/git lists, presets, palette entries) show a hand cursor and highlight on hover, with a tooltip describing the click action where useful.

### File Browser (`Ctrl+Shift+E`)
Left panel with the directory structure. Double-click a file to open it in the editor.

### Project Manager (`View → Project Manager`)
PSPad-style dock panel for organizing files into projects. The project is saved as a `.npqproj` file (JSON).

- **Toolbar**: New, Open, Save project; +File (adds file to selected group), +Group (creates a group), Remove
- **Tree**: expandable groups with associated files; double-click to open the file
- **Context menu** (right-click): open file, add file/group, remove
- Files are saved with absolute paths; the project is portable by copying both the `.npqproj` and the referenced files

### Function List (`Ctrl+Alt+G`)
Panel with the list of functions, classes, and methods in the current file. Updates automatically while typing.

- **Lazy update**: if the panel is hidden, the refresh is deferred to when it is opened (no unnecessary CPU usage)
- **Filter**: incremental search by function name
- **Sorting**: order of appearance in the file (default) or alphabetical (A↓ button)
- **Double-click**: jumps directly to the line in the file
- **Context menu**: go to line, copy function name
- **LSP document symbols**: with **Autocomplete → LSP** enabled, code files use the server's `textDocument/documentSymbol` tree (accurate for macros, nested types and generics); the built-in presets remain as immediate fallback and hidden-kind filters apply to both

Languages with dedicated parser: Python, JavaScript/TypeScript, C/C++, Go, Rust, Java, C#, Kotlin, Swift, PHP, Ruby, Lua, R, Perl, Bash, SQL, YAML, LaTeX, Markdown. Rust and TypeScript presets include traits/impl blocks, generics, interfaces, namespaces, arrow functions and nested methods.

### Include List
The **Include List** panel lists images, included files, and BibTeX references from LaTeX/Markdown documents, highlighting missing or unused items. Image tooltips show a thumbnail on hover, including files found in the reference folder but not yet included. The context menu can jump to the source line, open the file, or insert the reference.

### Build Panel (`` Ctrl+` ``)

The Build tab of the bottom panel. The terminal is a separate bottom tab (section 25) and advanced-search results live in their own panel (section 24).

**Tab "Build Output"**: text output of the build command with color-coded errors (red), warnings (yellow), and info (blue). The error list is clickable; click an error to jump to the line in the source file. After a successful LaTeX compilation, the PDF is automatically detected for the Preview panel.

**Tab "Errors"**: sortable error list with columns: File, Line, Message, Source. When "Unified Errors" is enabled (Build menu), LSP diagnostics are merged together with build errors.

**Tab "⚡ Tasks"**: quick task runner for arbitrary commands:
- **Auto-discovery** from project manifests in the detected project root: `Makefile`, `package.json` (npm scripts), `pyproject.toml` (taskipy), `Cargo.toml` (build/run/test/check/fmt/clippy/clean), `go.mod` (build/run/test/vet/gofmt), `tsconfig.json` (`tsc --noEmit`/`--watch`), `CMakeLists.txt` (configure with `-DCMAKE_EXPORT_COMPILE_COMMANDS=ON` for clangd + build), `Docker Compose`/`Dockerfile`, `justfile`
- **Test runner**: **Build&Run → Esegui test al cursore** detects the enclosing test in Rust (`#[test]`/`#[tokio::test]`), Go (`func Test…`), Python (`def test_…` by indentation), JS/TS (`test(...)`/`it(...)`) and C/C++ (`TEST(...)`/`TEST_F(...)`) and runs it in this Task tab; **Esegui tutti i test** runs the language's full suite (`cargo test`, `go test ./...`, `pytest -v`, `npm test`, `ctest`). The dedicated **Test** tab (Test Explorer) lists all discovered tests with status and can run single tests, all tests or only failed tests
- Double-click on a discovered task to run it
- Text field for manual commands (e.g. `pytest`, `cargo test`, `make lint`)
- **PTY toggle** for interactive programs with inline input field
- Color-coded output with error/warning detection

**Tab "⚡ Diagnostics"**: list of errors/warnings emitted by Language Servers (LSP):
- Grouped by file, with severity (ERR/WARN/INFO/HINT)
- Double-click: jumps to the exact file and line

**Tab "Debug"**: integrated DAP debugger:
- Controls: **Avvia**, **Continua**, **Passo** (step over), **Entra** (step into), **Fuori** (step out), **Stop**, **Breakpoint** and **Pulisci BP**
- Breakpoints: click directly in the gutter (outside the fold margin) or use **Build&Run → Attiva/disattiva breakpoint** (`Ctrl+F9`); red dots mark them. Breakpoints, conditions and logpoints are saved per project in `.oxipad/breakpoints.json` and restored when opening files of the same project
- **Breakpoint condizionale…** and **Logpoint…** open a prompt for the current line (empty value removes it); `condition` and `logMessage` are sent to the adapter in `setBreakpoints`
- When the program stops: thread selector, clickable call stack, selected frame's **expandable** scopes/variables (click a structured variable to load its children), a **Watch** field to evaluate expressions on the selected frame, a **REPL console** field and program/adapter output
- **Build before debug**: if the C/C++/Rust executable is missing, **Avvia debug** starts the normal Build and launches the debugger automatically when it succeeds
- Launch configuration: `.oxipad/debug.json` in the project tree can set `"adapter": "program args"` and any DAP `launch` arguments (`program`, `args`, `env`, `cwd`, `mode`, …) or a nested `"launch"` object; useful for JS/TS adapters as well
- Adapters: `debugpy` (`python3 -m pip install debugpy`) for Python, `dlv` (`go install github.com/go-delve/delve/cmd/dlv@latest`) for Go, `lldb-dap`/`lldb-vscode` for C/C++/Rust (Cargo workspace `target/debug/<crate>` or file name next to the source / in `build/` / `bin/` for C/C++); any language or custom setup can be driven with `OXIPAD_DAP_COMMAND` + `OXIPAD_DAP_LAUNCH`

**Tab "Test"**: Test Explorer:
- **Rileva test** scans the project sources (Rust, Go, Python, JS/TS, C/C++) and lists every test file/function with status icons (passed ✓, failed ✗, running …, not run ○)
- Click a test to run it, **Esegui tutti** runs the project test command (`cargo test`, `go test ./...`, `npm test`, `pytest -v`, `ctest`), **Riesegui falliti** reruns only failed tests
- Output remains in the Task tab; statuses are parsed from Cargo/Go (including subtests)/pytest/CTest/Jest/Vitest-style output (including ✓/✗ marks) and updated when the task finishes

---

## 12. Multi-Cursor

Multi-cursor allows editing multiple points in the text simultaneously. The feature is powered by Scintilla's native multiple-selection API: typing, backspace, delete, and all standard editing operations work across all cursors at the same time.

| Action | Shortcut |
|---|---|
| Select next occurrence | `Ctrl+D` |
| Select all occurrences | `Ctrl+Shift+D` |
| Add cursor above | `Ctrl+Alt+↑` |
| Add cursor below | `Ctrl+Alt+↓` |
| Insert incremental numbers | `Ctrl+Shift+Alt+C` |
| Remove extra cursors | `Esc` |

### Detailed Behavior

**`Ctrl+D` — Select next occurrence:**
- First press with no selection: selects the word under the cursor.
- Each subsequent press: finds the next occurrence of the current selection in the document and adds it as an additional cursor/selection.
- If the end of the document is reached, the search wraps around to the beginning.
- Once multiple selections are active, typing replaces all of them simultaneously.

**`Ctrl+Shift+D` — Select all occurrences:**
- Selects all occurrences of the current word or selection in one operation.
- All occurrences become active cursors immediately.

**`Ctrl+Alt+↑` / `Ctrl+Alt+↓` — Add cursor above/below:**
- Adds a cursor on the line above/below the topmost/bottommost existing cursor, at the same column.
- Repeating the shortcut continues adding cursors in the same direction.
- Column is clamped to the actual line length if the target line is shorter.

**`Ctrl+Shift+Alt+C` — Insert incremental numbers:**
- Requires multiple active cursors/selections.
- Replaces each selection (from top to bottom) with 1, 2, 3, etc.
- Useful for numbering lists or creating indexed identifiers.

**`Esc` — Remove extra cursors:**
- Clears all additional cursors and returns to a single cursor/selection (the main one).

### Typical Workflow

1. Place the cursor on a word you want to rename.
2. Press `Ctrl+D` to select the word.
3. Press `Ctrl+D` again to add the next occurrence.
4. Repeat until all desired occurrences are selected (or use `Ctrl+Shift+D` to select all at once).
5. Type the new name; all selected occurrences are replaced simultaneously.
6. Press `Esc` if you want to exit multi-cursor mode without typing.

---

## 13. Split View

Divides the editor area into two panels for working on two files (or two points of the same file) simultaneously.

| Action | Shortcut |
|---|---|
| Vertical split (side by side) | `Ctrl+Alt+2` |
| Horizontal split (top/bottom) | `Ctrl+Alt+3` |
| Rotate split orientation | `Ctrl+Alt+R` |
| Move tab to other panel | `Ctrl+Alt+M` |
| Sync cursor between panels | View menu → Split View |
| Sync zoom between panels | View menu → Split View |
| Remove split | `Ctrl+Alt+1` |
| Close current panel | `Ctrl+Alt+W` |

**Sync zoom between panels** keeps the zoom level of the current editors aligned. When enabled, it immediately copies the primary panel's zoom to the secondary panel; the setting is remembered between launches. Subsequent zoom changes are propagated in both directions.

### Tiling editor

The editor can be divided into any number of panels by drag & drop.

- Drag a file from the **File Browser** (or from another application) into the editor area:
  - in the **centre** of a panel (or onto its tab strip), the file opens in that panel;
  - on an **edge** (left, right, top, bottom), a new panel is created: a dark overlay previews where it will be placed. In the centre the overlay highlights the whole panel.
- Splits are recursive: dropping another file near the bottom of an already split panel splits only that panel.
- You can **drag a tab** from one panel to another (including onto its tab strip): the editor is moved without losing its undo history, file watcher or lexer state.
- Closing or moving away the last tab of a panel **closes the panel** itself: no empty tabs are created. Only the last remaining panel keeps an empty tab.
- `Ctrl+Alt+2`/`Ctrl+Alt+3` split the active panel; `Ctrl+Alt+1` closes the active panel moving its tabs into the adjacent one; `Ctrl+Alt+W` does the same from the menu.
- The panel layout is saved in the session and restored at startup. Loading a named session first closes current documents through the normal Save/Discard/Cancel flow, then restores the saved layout.
- With tiling disabled, tab moving and reordering still work: only new drag & drop splits are turned off.
- With **Split only files dragged from the File Browser** enabled, only files coming from the side panel create new panels; files dragged from other applications open in the current panel. Moving tabs between panels still works.

Preferences → Editor lets you disable tiling, restrict it to File Browser files or adjust the width of the edge zone that triggers a split.

---

## 14. Sessions and Restore

OxiPad automatically saves the session on close:

- Open files (path, cursor position, encoding)
- Dock widget layout (position and size of panels)
- Bookmark state

On next startup, files are reopened automatically (if enabled in Preferences → File → Restore session).

**Auto-backup:** if enabled in Preferences, saves a `.bak` copy of every modified file at regular intervals in the configured folder.

**Autosave copies in the backup folder** (`file/autosave_to_backup`): named `<file>.<path id>.autosave`, so files with the same name in different folders keep separate copies.

**Exiting with unsaved changes:** the dialog lists the modified documents and offers **Cancel**, **Close without saving** and **Save all and exit**. The last one exits only when everything was saved; otherwise the exit is cancelled and the first remaining document becomes active (an untitled one opens *Save as*). When the session keeps unsaved buffers, the dialog says so.

**What saving preserves:** a symbolic link stays a link (its target is rewritten), existing permissions are kept and new files follow the umask. Trimming, final newline and format-on-save are one undoable step, so the undo history survives saving. A failed save shows a notice with **Retry** that stays until the save succeeds or you dismiss it.

**Auto-save on focus loss:** if enabled in Preferences → File → Auto-save, silently saves all modified files with a path on disk every time the window loses focus (e.g. switching to another application). Files that also changed on disk since OxiPad last read them are skipped, so the external version is never overwritten without a choice.

**Named sessions:** via **Tools → Session Manager…** you can save and restore groups of files as named sessions independent of the automatic session.

**Crash recovery** (`file/crash_recovery`, on by default): every 30 s, unsaved/untitled buffers are written atomically to `<data>/recovery.json`. A regular exit removes it; if it is still there at startup, the last run crashed and a dialog lists the buffers: **Restore** reopens them (replacing older untitled session buffers, no duplicates), **Discard**/`Esc` keeps the file as `recovery.prev.json`. Restored file-backed buffers stay modified, so *Diff with saved file* shows the differences. Not covered: documents over 64 MB.

**Deferred session tabs** (`file/defer_session_tabs`, on by default; `file/defer_tabs_threshold_mb`, default 4 MB, 0 = never): documents restored from a session above the threshold are only loaded when first activated. `file/prefetch_budget_mb` (default 256) bounds background prefetching.

---

## 15. Preferences

Open with `Ctrl+Alt+P` or **Tools → Preferences…**. The dialog has nine tabs (Editor, Appearance, File, Autocomplete, Preview, Build, Function List, Language, AI) plus **Reset to Defaults**, **OK**, **Cancel** and **Apply** buttons; the settings file path is shown at the bottom. Changes are visible immediately; **Apply** snapshots the current values, and **Cancel** (or ✕) restores the last applied snapshot (or the values at open time), while **OK** keeps them. Resetting to defaults also resets the (separate) formatter settings; build profiles and the session are kept. [Appendix B](#28-complete-settings-key-reference-appendix-b) lists **every** schema key with its default; below is what each tab exposes.

The Preferences dialog has a **Cerca impostazioni…** search box: typing filters a quick catalog of settings (name/keywords) and clicking a result jumps to the corresponding tab. Right-click a document tab for **A capo automatico (questo documento)**, which overrides the global word-wrap setting for that tab only (`tab_word_wrap`, not persisted). Diagnostic messages from build/LSP also appear inline at the end of the affected line. The setting `editor/context_menu_hidden` (string list) hides context-menu entries whose label contains any listed text.

### Editor tab
Font size (`editor/font_size`, ±), font family (`editor/font_family`, “Automatic” + installed monospace families), tab width (`editor/tab_width`), side-panel width, toggles: Line numbers, Word wrap, Minimap, Use tabs instead of spaces (`editor/use_tabs`), Auto-indent, **Vim mode** (`editor/vim_mode_enabled`, applies to open documents at once), guide column (`editor/edge_column`, 0 = off), typewriter dead-zone rows (`editor/typewriter_deadzone`); under “Editor tiling”: Split editor by dragging files onto edges (`view/tiling_enabled`) and edge-zone size (`view/tiling_edge_percent`, default 25 %). Applied immediately.

### Appearance tab
Under **LaTeX layout**, **When opening a .tex file, activate the LaTeX layout (TeXstudio style)** (`view/latex_layout_on_open`, off by default) opens Structure and Include on the left, Build/Log at the bottom and PDF Preview on the right when the active tab becomes a LaTeX document, giving a TeXstudio-like workspace; switching to a non-LaTeX tab closes again only the panels that were opened automatically (panels you opened yourself, or closed and reopened yourself while in the LaTeX tab, stay open). You can still dock, close or rearrange panels freely afterwards, and a restored session keeps its saved panel layout until you actually switch tabs.

Active theme name with **Choose theme…**, **Import…**, **Export…** (JSON) and **Edit theme…** (live preview) buttons (`theme/active`, custom themes in `themes_custom.json`); inside the theme editor, **Genera da 2 colori (sfondo + testo)** creates a complete coordinated theme from just two colors and saves/activates it as a custom theme; Follow system theme (`theme/follow_system`); Toolbar visible (`view/toolbar`); Full file path in title bar (`view/window_title_full_path`, on by default: the window title bar shows the full path of the active file instead of just its name); under “Accessibility”: interface zoom 80–200 % (`view/ui_scale`, live), Minimum WCAG AA contrast (`theme/min_contrast`, raises editor palette and tokens of any theme to ≥ 4.5:1), Status bar (`view/statusbar`).

### File tab
Default encoding (UTF-8, UTF-8-BOM, Latin-1, CP1252, GB2312, UTF-16), default line ending (LF/CRLF/CR); toggles: Backup on save (`.bak`), Trim trailing spaces on save, Add newline at end of file, Autosave on focus loss, Reload files changed on disk (`file/autoreload_on_change`), Load session documents only on activation (`file/defer_session_tabs`), defer threshold MB (0 = never), maximum recent files (`file/recent_max`), Crash recovery every 30 s (`file/crash_recovery`), Periodic autobackup, Autosave into the backup folder (`file/autosave_to_backup`), autobackup interval minutes and folder (empty = next to the file); under “Session”: Restore session, Restore unsaved buffers.

### Autocomplete tab
Enable autocomplete (`autocomplete/enabled`); source toggles Words from all tabs (`cross_tab`), Snippets, API dictionaries, LSP (`autocomplete/lsp`, on by default: when no explicit choice is saved it activates only if the language server is installed); activate after N characters (`autocomplete/threshold`, default 2); CWL directories for LaTeX completion (`latex/cwl_directories`, separated by `;` or `:`); per-language LSP commands (`lsp/commands`, e.g. `rs=rust-analyzer; go=gopls; ts=typescript-language-server --stdio`); toggles for LSP diagnostics on save (`lsp/diagnostics_on_save`), semantic tokens (`lsp/semantic_tokens`), end-of-line inlay hints (`lsp/inlay_hints`) and LSP formatting on save (`lsp/format_on_save`, used when the external formatter is not configured). Note: `Ctrl+Space` always requests LSP completion when a server exists, even with `autocomplete/lsp` off; when it is on, LSP items are also requested as you type, completion is triggered after `.`, `->`, `::`, `/` and quotes in code files, and signature help appears on `(`/`,`. The built-in engine ships snippets and API dictionaries for C/C++, Go, Rust, TypeScript, JavaScript, Python, Bash, HTML, CSS, SQL, Java, C#, JSON, YAML and LaTeX; code snippets use VSCode-style tab stops (`$1`, `${1:default}`).

### Preview tab
Preview delay ms (`preview/delay_ms`, default 500); Cursor ↔ preview sync (`preview/sync_cursor`); Click in PDF → source (reverse SyncTeX, `preview/sync_reverse`); Mermaid rendering (`preview/mermaid`); Use Poppler (`pdftoppm`) for PDF preview (`preview/renderer` = `pdftoppm` vs internal `hayro`); Background color around PDF pages (`preview/pdf_canvas`, cycled with **Cambia sfondo PDF**; empty = theme); Document-defined LaTeX commands/environments toggle (`latex/user_constructs`); External PDF viewer command (`preview/external_viewer_command`, e.g. `zathura {PDF}`, empty = system default).

### Build tab
Save before building (`build/save_before`); Respect `% !TEX program` (`build/respect_magic_program`); Always keep output panel visible (`build/panel_always`); Build automatically on save (`build/trigger_on_save`); Unified errors (LSP + Build) (`build/unified_errors`); Auto-rerun LaTeX when more passes are needed (`build/auto_rerun`, on by default); build timeout seconds (`build/timeout_seconds`, default 300, 0 = never); maximum output lines (`build/output_max_lines`, default 10,000); external terminal: preset list plus custom command (`build/terminal_cmd`, `{DIR}` = folder, empty = internal panel).

### Function List tab
Bundled per-language presets (name, extensions, pattern count) with enable/disable dots — enabled presets replace the built-in parsers for that language; selecting a preset shows its pattern kinds, each hideable per language (`function_list/hidden_kinds`, `hidden_kinds_by_lang`, `disabled_presets`); toggle “Project parser for multi-file LaTeX” (`function_list/latex_prefer_project_parser`).

### Language tab
Interface language chooser (Italian, English, German, Spanish, French, Polish, Russian, Chinese, Hindi — see [section 29](#29-themes-languages-accessibility); applied immediately, English fallback for missing strings); Shortcut profile chooser (OxiPad / Notepad++ / UltraEdit / VS Code / TeXstudio, `editor/shortcut_profile`); Compact LaTeX menu toggle (`view/latex_menu_compact`, off by default — the snippet submenus move to the command palette); LanguageTool grammar check toggle + **LanguageTool Settings…** and **Formatter Settings…** buttons (separate panels/files).

### AI tab
Shows the current endpoint/model (`ai/endpoint`, `ai/model`) and opens the AI settings (`OXIPAD_AI_*` environment variables take precedence over saved values there).

---

## 16. Single Instance

OxiPad manages single instance via a local socket. If it is already open and you try to launch a second instance (e.g. with "Open with..." from the file manager), the file is sent to the already-open window and the second instance terminates immediately.

The existing window is automatically brought to the foreground even if it was minimized.

```bash
# If OxiPad is already open, this opens the file in the existing session
oxipad new_file.py
```

Works automatically on Linux, Windows, and macOS without any configuration.

---

## 17. LaTeX Support

This section is a summary. See the dedicated [complete LaTeX manual](MANUAL_LATEX_EN.md)
for the full build, preview, multi-file, SyncTeX and troubleshooting reference.

OxiPad has comprehensive LaTeX support. The editor, checkers, PDF viewer and SyncTeX parsing are built in (Rust); the **external tools** (a TeX distribution, `synctex`, `texlab`, ChkTeX, …) are optional system programs — features that need them degrade to the built-in fallbacks when they are absent, and the missing entries are reported as skipped (see [Known limitations](#30-known-limitations)). `./install.sh --deps` can install the system libraries.

![A LaTeX source with the live PDF preview open on the right](img/pdf-preview.png)

*The built-in PDF preview next to the source: page navigation, zoom, crop, continuous/single-page modes, SyncTeX follow and the TeX↔PDF jumps.*

### Features Always Available (no extra dependencies)
- **Full LaTeX syntax highlighting**
- **Code folding** for environments (`\begin{...}` / `\end{...}`)
- **Command tooltips**: resting the mouse over a LaTeX command shows a VS Code–style popup anchored to the pointer: the top section is a monospaced code block with the usage signature, variants (such as `\includegraphics*`) and a concrete example, and the bottom section holds the description, a structured **Options** list, the required package and the command reference. The table covers the upstream commands plus commands and environments from the bundled CWL data. Hovering `\begin{env}` or `\end{env}` (or the environment name inside the braces) resolves the specific environment entry; common commands and environments document their options (for example `\includegraphics` with `width`, `height`, `keepaspectratio`, `trim`, `viewport`, `page`, `pagebox`; `itemize` and `enumerate` with enumitem's `leftmargin`, `label`, `noitemsep`, `resume`) and show multi-line examples. Hovering inside an option group such as `\includegraphics[width=...]` keeps the command tooltip open and highlights the option under the pointer. Definitions local to the current document (`\newcommand`, `\renewcommand`, `\providecommand`, `\NewDocumentCommand`, `\newenvironment`, `\NewDocumentEnvironment`, `\newtcolorbox`, `\newtheorem`, `\def`, `\let`, `\DeclareMathOperator`) are parsed dynamically: hovering the command or its environment shows its generated signature, arguments, default value, source line and a compact header of the definition.
- **Contextual autocomplete**: typing `\cite{` → BibTeX keys; `\ref{` → labels; `\begin{` → environments; `\usepackage{` → packages; `[` → command/environment/package options. Inside option groups, `,` completes the next key and `=` completes values when available from CWL files.
- The completion list closes with `Esc`, a click in the editor, moving the cursor to another line, or after 8 seconds of inactivity. After an explicit dismissal it stays off for the rest of the current word/command (pending LSP responses are discarded): it starts again on a space, a bracket or a new token, or immediately with `Ctrl+Space`.
- **Package-specific autocomplete**: when the document uses `\usepackage{multicol}`, `\usepackage{tabularx}`, `\usepackage{longtable}`, `\usepackage{tabulary}`, etc., package-specific commands are automatically suggested (e.g. `\columnbreak`, `\endhead`, `\endfirsthead`, column templates `X`, `lX`, `LCR`...)
- **Build panel**: configurable compilation profiles (pdflatex, xelatex, lualatex, latexmk, etc.)
- **Clickable errors**: click an error in the build output to jump to the line in the source
- **Markup shortcuts**: `Ctrl+B` → `\textbf{...}`, `Ctrl+I` → `\textit{...}`, `Ctrl+Shift+X` → `\sout{...}`
- **Document structure** (Function List): sections, labels, figures, tables of the `.tex` file
- **Multi-file support**: labels, BibTeX keys, and custom commands extracted from the entire project following `\input{}`, `\include{}`, `\subfile{}`
- **LaTeX environment popup**: triggers as early as `\be` or `\en`; renaming an environment automatically synchronizes the matching `\begin{...}` / `\end{...}` pair.
- **BibTeX Wizard**: from **LaTeX → BibTeX Wizard**, create guided bibliography entries, generate a key, and look up bibliographic data from a DOI via Crossref; copy or insert the resulting entry.
- **Balance checker**: detects unbalanced `\begin{}`/`\end{}` in real time with gutter markers
- **Table column checker**: in `tabular`, `tabular*`, `tabularx`, `tabulary`, `array`, `longtable`, `supertabular`, and `xltabular` environments, compares the number of columns declared in the column spec (e.g. `{lXXXXXXX}`) against the actual number of columns in each body row. If a row has **more** columns than declared, only the excess part is underlined in amber (from the extra `&` onward); if the column spec declares **more** columns than any row actually uses, only the excess letters (`X`, `l`, `c`, `r`, `p`…) in the column spec itself are underlined. `\multicolumn{N}{...}{...}` is correctly counted as N columns.
- **TikZ checker**: reports top-level drawing commands (`\draw`, `\path`, `\fill`, …) without a terminating semicolon inside `tikzpicture`; nested `\node`/`\foreach` inside a path are not treated as separate commands.
- **LaTeX sections**: project structure also recognizes short titles such as `\section[Table of contents entry]{Full title}` and uses the short entry for navigation.

### External tools (optional system programs)

| Feature | Needs | Fallback when absent |
|---|---|---|
| PDF preview / thumbnails | built-in Rust PDF engine (or Poppler with the Preview toggle) | — |
| Equation hover rendering | built-in math preview | — |
| SyncTeX editor ↔ PDF | `synctex` CLI from the TeX installation (a Tectonic round trip was verified on the pre-release machine; never verified on the N97 dev machine) | forward search unavailable, preview still opens |
| Semantic navigation / completion | `texlab` (optional) | local multi-file parsing |
| ChkTeX / lacheck / latexindent / tex-fmt | the respective binaries | internal checker stays active |

### Project tools and semantic navigation

The dynamic **LaTeX** menu includes tools that build on the existing project,
checker and build infrastructure:

- **TeXstudio-like layout**: enable **Tools → Preferences → Appearance →
  When opening a .tex file, activate the LaTeX layout (TeXstudio style)**
  (`view/latex_layout_on_open`) to open Structure/Include on the left,
  Build/Log at the bottom and Preview PDF on the right automatically when a
  `.tex` file is opened. The TeXstudio shortcut profile (Preferences →
  Language → Shortcut profile) maps `F5` to **Compile and show** (Build & View).
- **Symbol Palette**: searchable (type in the filter field) LaTeX commands
  grouped by Greek letters, uppercase Greek, operators, relations, arrows,
  delimiters, misc symbols and font commands, with a rich set of math
  templates in the LaTeX Wizard (matrix, cases, fractions, roots, integrals,
  summations, limits, vectors and theorem environments).
- **Citation chooser**: searches BibTeX keys across the current project and
  inserts the selected key without replacing the BibTeX entry wizard.
- **Semantic navigation**: Ctrl-click or hover over `\ref`, `\pageref`,
  `\eqref`, `\hyperref`, labels and citation keys. Local multi-file parsing is
  used when texlab is not available; existing LSP navigation remains available.
- **Project Dashboard**: shows resolved root, source count, output/PDF paths,
  selected profile, project health, auxiliary tools and toolchain availability.
- **Global References**: scans definitions, references, citations, duplicate or unique labels, **bibliography keys from the project `.bib` files** (`\bibliography`, `\addbibresource`, `\addglobalbib`), and
  unused labels, missing includes and missing assets in the resolved project.
  Double-clicking an item navigates to its source location.
- **Toolchain**: displays paths and versions for LaTeX engines, latexmk,
  BibTeX/Biber, SyncTeX, texdoc, ChkTeX, lacheck, latexindent and index tools.
- **External PDF viewer**: the Preview preferences accept a command such as
  `zathura {PDF}` or `SumatraPDF.exe {PDF}`. Leave it empty to use the system
  default viewer; the `{PDF}` token is replaced safely as one argument.

### External LaTeX tools

The internal checker remains active independently. From **LaTeX → Project Tools** you can explicitly run optional external tools:

- **ChkTeX** or **lacheck**: diagnostics are parsed into a navigable list.
- **latexindent**: formats the document only after a successful subprocess;
  the original text is preserved on failure and the replacement is one undo
  operation.
- **texdoc** and **CTAN**: package/command documentation is available from the
  editor context menu. Static offline tooltips remain the fallback.

For a complete toolchain, the recommended commands are `pdflatex`, `xelatex`,
`lualatex`, `latexmk`, `bibtex`, `biber`, `synctex`, `texdoc`, `chktex`,
`lacheck`, `latexindent`, `makeindex` and `makeglossaries`. On Arch Linux,
`texlive-meta` covers most of TeX Live; install the remaining BibLaTeX,
formatter and LSP components with:

```bash
sudo pacman -S biber perl-yaml-tiny perl-file-homedir texlab
```

`perl-yaml-tiny` and `perl-file-homedir` are required for the `latexindent`
script to start. `texlab` is optional: OxiPad keeps local semantic
navigation and completion fallbacks when no LSP server is installed.

### Indexes, glossaries and recipes

The LaTeX menu can insert `\makeindex`, `\makeglossaries` and
`\makenomenclature`, or run their processors against the configured output
directory. The Build menu has an optional **automatic auxiliary tools** toggle;
when enabled, source commands are detected and the sequence is run as:

```text
LaTeX → makeindex/makeglossaries/nomencl → LaTeX finale
```

**Bibliography on Compile (`F6`).** When the profile runs the engine directly
(for example `LaTeX (pdflatex)`, not `latexmk`), the same toggle also processes
the bibliography: after the first pass, if the document uses `biblatex` with
Biber (a `.bcf` file was produced) or classic BibTeX (`\bibdata` in the `.aux`),
OxiPad runs `biber`/`bibtex` and then the engine again, so citations are
resolved without switching to `F7`. The bibliography tools also search the
document folder for `.bib`/`.bst` files when the profile writes auxiliary files
to a separate output directory or RAM disk. The automatic re-runs that follow
do not repeat the bibliography step, and stop instead of looping when
`biblatex` reports that BibTeX/Biber must be re-run. `F7` (Build) still relies
on `latexmk`.

**Reference check.** *LaTeX Reference Check…* lists undefined references,
undefined citations (a `\cite` key missing from every `.bib`/`\bibitem`),
duplicate labels and unused labels; undefined citations are also underlined in
the editor.

The **LaTeX recipes** dialog selects the active LaTeX profile and displays its
commands and pipeline. It is a compatibility layer over the existing global
and project profiles, so existing `.notepadpq-build.json` and build settings
remain valid.

### Table and equation assistants

The **LaTeX** menu provides two complementary tools:

- **LaTeX Wizard**: generates equations, environments and tables with editable
  cell content. Its generated-code preview has enough space to review or edit
  the result before insertion.
- **Quick Table**: quickly configures the environment, alignments, borders,
  merges, caption and label. It is intended for visual table-layout setup
  without manually filling every generated cell.

They are not duplicates: the wizard is content- and multi-purpose-oriented,
while Quick Table is focused on visual table layout.

### Configurable package completion

TeXstudio-style `.cwl` files are loaded lazily from built-in, user, configured
and project directories. Existing static completion remains the fallback.
Additional directories can be configured through the LaTeX completion settings
or the `latex/cwl_directories` preference. Malformed files are ignored.

### Image drag and drop

Dropping a local PNG, JPEG, SVG, PDF or other supported image onto a LaTeX
editor opens the existing figure assistant with the path pre-filled. After
confirmation it generates `\includegraphics`, dimensions, the `figure`
environment, caption and label according to the selected options; the path is
made project-relative when possible and `graphicx` is ensured in the preamble.
Drops in other languages continue to use the normal file-opening behavior.

---

## 18. Regular Expressions: Complete Reference

Regexes use the Rust `regex` engine through a Python-compatibility layer (`crates/oxi-regex/src/python_compat.rs`): patterns are first compiled with `regex`, and constructs it cannot express fall back to `fancy-regex`. Available wherever the "Regular expression" option is present. The inline manual appears automatically in the Find panel when the checkbox is activated. Differences from Python `re`: the base Rust engine has no look-around or backreferences (those are handled by the fancy fallback when the pattern needs them), and `\d`/`\w`/`\s` are Unicode-aware by default. Replacement fields accept `\1`, `\2`, … and `\g<n>`.

### Basic Metacharacters

| Pattern | Meaning |
|---|---|
| `.` | Any character except newline |
| `\d` | Decimal digit `[0-9]` |
| `\D` | Non-digit |
| `\w` | "Word" character `[a-zA-Z0-9_]` |
| `\W` | Non-word character |
| `\s` | Whitespace (space, tab, `\n`, `\r`) |
| `\S` | Non-whitespace |
| `\b` | Word boundary (between `\w` and `\W`) |
| `\B` | Non-word boundary |
| `\n` | Newline |
| `\t` | Tab |

### Quantifiers

| Pattern | Meaning |
|---|---|
| `*` | 0 or more times (greedy) |
| `+` | 1 or more times (greedy) |
| `?` | 0 or 1 time |
| `*?` | 0 or more times (non-greedy) |
| `+?` | 1 or more times (non-greedy) |
| `{n}` | Exactly n times |
| `{n,}` | At least n times |
| `{n,m}` | Between n and m times |

### Anchors

| Pattern | Meaning |
|---|---|
| `^` | Start of line |
| `$` | End of line |

### Character Classes

| Pattern | Meaning |
|---|---|
| `[abc]` | One of a, b, c |
| `[^abc]` | None of a, b, c |
| `[a-z]` | Any lowercase letter |
| `[A-Z]` | Any uppercase letter |
| `[0-9]` | Any digit |
| `[a-zA-Z0-9]` | Alphanumeric |

### Groups and Alternation

| Pattern | Meaning |
|---|---|
| `(...)` | Capturing group |
| `(?:...)` | Non-capturing group |
| `(?P<n>...)` | Named group |
| `a\|b` | Alternation: a or b |

### References (in the Replace field)

| Pattern | Meaning |
|---|---|
| `\1`, `\2` | Value of group 1, 2, ... |
| `\g<n>` | Value of named group |

### Practical Examples

| Find | Replace | Effect |
|---|---|---|
| `\d+` | `NUM` | Replace all numbers with `NUM` |
| `\bdef\s+(\w+)` | `def \1` | Normalize spaces after `def` |
| `(\w+)@(\w+)\.(\w+)` | `[\1 at \2 dot \3]` | Obfuscate emails |
| `^\s+` | `` | Remove leading spaces from each line |
| `\s+$` | `` | Remove trailing spaces from each line |
| `^(.+)$` | `> \1` | Add `>` to each line (quote) |
| `  +` | ` ` | Reduce multiple spaces to one |
| `#.*$` | `` | Remove Python comments (simplified) |

---

## 19. Keyboard Shortcuts: Summary

**Profiles.** Preferences › Language › *Shortcut profile* (also on the
welcome page) switches to the key combinations of Notepad++, UltraEdit,
VS Code or TeXstudio: for example Notepad++ uses Ctrl+D to duplicate a line,
Ctrl+Shift+↑/↓ to move it, Ctrl+L to delete it and Ctrl+Q to toggle a
comment; VS Code uses Alt+↑/↓, Ctrl+/ and Ctrl+P; TeXstudio maps F5 to
**Compile and show** (Build & View). A key taken by the
profile is removed from the command that had it before; shortcuts you set
yourself always win. The tables below show the OxiPad profile.

**Compact LaTeX menu.** The same page can hide the snippet submenus
(boxes, character styles, font size, spacing, accents, review and magic
comments) from the LaTeX menu; they stay in the command palette
(Ctrl+Shift+P) with the same shortcuts.

### File

| Shortcut | Action |
|---|---|
| `Ctrl+N` | New file |
| `Ctrl+O` | Open |
| `Ctrl+S` | Save |
| `Shift+Ctrl+S` | Save as / Save all |
| `Ctrl+W` | Close tab |
| `Shift+Ctrl+W` | Close all |
| `Ctrl+Q` | Exit |
| `Shift+Ctrl+R` | Reload from disk |
| `Ctrl+P` | Print |
| `Ctrl+Tab` | Quick tab switching (MRU order) |

### Edit

| Shortcut | Action |
|---|---|
| `Ctrl+Z` | Undo |
| `Ctrl+Y` | Redo |
| `Ctrl+X` / `C` / `V` | Cut / Copy / Paste |
| `Ctrl+A` | Select all |
| `Ctrl+E` | Toggle comment |
| `Ctrl+Shift+I` | Indent |
| `Ctrl+U` | Unindent |
| `Ctrl+Alt+U` | Invert case |
| `Ctrl+B` | Bold (Markup) |
| `Ctrl+I` | Italic (Markup) |
| `Ctrl+Shift+X` | Strikethrough (Markup) |
| `Alt+E` | Wrap in Environment / Tag |
| `Alt+T` | Align Table |

### Search and Navigation

| Shortcut | Action |
|---|---|
| `Ctrl+Shift+P` | **Command Palette** |
| `Ctrl+Shift+G` | **Goto Anything (open file / line / symbol / command)** |
| `Ctrl+F` | Quick search bar |
| `Ctrl+Shift+F` | Open Find and Replace dialog |
| `Ctrl+H` | Open Replace dialog |
| `F3` | Find next |
| `Shift+F3` | Find previous |
| `Ctrl+Shift+F2` | Search bar / incremental search (toggle) |
| `Ctrl+Alt+F` | Find and Replace in Directory |
| `Ctrl+G` | Go to line |
| `Ctrl+]` | Go to matching bracket |
| `Alt+↑` / `Alt+↓` | Previous / next build error |

### Color Highlighting

| Shortcut | Action |
|---|---|
| `Ctrl+1` | Highlight in Red |
| `Ctrl+2` | Highlight in Green |
| `Ctrl+3` | Highlight in Blue |
| `Ctrl+4` | Highlight in Orange |
| `Ctrl+5` | Highlight in Purple |
| `Ctrl+0` | Remove all marks |

### Bookmarks

| Shortcut | Action |
|---|---|
| `Ctrl+F2` | Toggle bookmark on current line |
| `F2` | Next bookmark |
| `Shift+F2` | Previous bookmark |

### View

| Shortcut | Action |
|---|---|
| `Alt+Z` | Word wrap |
| `Ctrl+=` | Zoom in |
| `Ctrl+-` | Zoom out |
| `Ctrl+0` | Reset zoom |
| `F11` | **Writing mode (distraction-free)** |
| `F12` | Preview |
| `Ctrl+Shift+E` | File Browser |
| `Ctrl+Alt+G` | Function List |
| `` Ctrl+` `` | Show/hide Bottom Panel |
| `Ctrl+Shift+`` | Terminal tab |
| `Ctrl+Alt+N` | Plain text mode (per tab) |
| `Ctrl+Shift+`` | Terminal tab |

Note: `Ctrl+Alt+T` is **Text → Convert to Table → Markdown**, not the terminal.
| `F4` | Spell check |
| `Ctrl+Shift+L` | Toggle Language Toolbar |
| `Ctrl+Alt+L` | Toggle task (Markdown task list `[ ]` ↔ `[x]`) |

### Multi-Cursor

| Shortcut | Action |
|---|---|
| `Ctrl+D` | Select next occurrence |
| `Ctrl+Shift+D` | Select all occurrences |
| `Ctrl+Alt+↑` | Add cursor above |
| `Ctrl+Alt+↓` | Add cursor below |
| `Ctrl+Shift+Alt+C` | Insert incremental numbers |
| `Esc` | Remove extra cursors |

### Split View

| Shortcut | Action |
|---|---|
| `Ctrl+Alt+1` | Remove split |
| `Ctrl+Alt+2` | Vertical split |
| `Ctrl+Alt+3` | Horizontal split |
| `Ctrl+Alt+R` | Rotate orientation |
| `Ctrl+Alt+M` | Move tab to other panel |

### Other

| Shortcut | Action |
|---|---|
| `Ctrl+Alt+P` | Preferences |
| `Insert` | Overwrite mode |
| `F6` | Compile |
| `F7` | Build |
| `F8` | Build profiles |
| `Ctrl+F5` | Debug: start |
| `Shift+F5` | Debug: stop |
| `F10` | Debug: step over while a debug session is active; otherwise opens the menu bar |
| `Ctrl+F9` | Debug: toggle breakpoint |
| `Ctrl+F12` | LSP: Go to definition |
| `Shift+F12` | LSP: Show references |
| `Shift+F6` | LSP: Rename symbol |
| `Alt+Shift+F` | Text: Format Document (internal) |
| `Ctrl+Alt+Shift+F` | LSP: Format Document |
| `Ctrl+Alt+A` | Open/close AI Assistant panel |
| `F1` | Context help (searches the manual for the word under the cursor or the hovered menu entry; Enter opens the first match in the help dialog) |

---

## 20. LSP: Language Server Protocol

OxiPad uses an installed LSP server for the languages below. Interactive requests and diagnostics share a persistent server session per workspace (root detected from `Cargo.toml`, `package.json`, `tsconfig.json`, `pyproject.toml`, `go.mod`, `CMakeLists.txt`, `compile_commands.json` or `.git`). Diagnostics can be requested on demand and also run automatically after saving a file when **Autocomplete → LSP** is enabled.

### Supported Servers

| Language | Server | Extensions | Installation |
|---|---|---|---|
| Python | `pylsp` | `.py` | `pip install python-lsp-server` |
| C/C++ | `clangd` | `.c`, `.h`, `.cc`, `.cpp`, `.hpp`, … | `apt install clangd` / `pacman -S clang` |
| Rust | `rust-analyzer` | `.rs` | `rustup component add rust-analyzer` |
| Go | `gopls` | `.go` | `go install golang.org/x/tools/gopls@latest` |
| TypeScript/JS | `typescript-language-server` | `.js`, `.jsx`, `.mjs`, `.cjs`, `.ts`, `.tsx`, `.mts`, `.cts` | `npm i -g typescript-language-server` |
| LaTeX | `texlab` | `.tex`, `.latex` | download from github.com/latex-lsp/texlab |

### Features

| Feature | How to use |
|---|---|
| **Diagnostics** (errors/warnings) | **Build&Run → Show Diagnostics** on demand, and automatically after each save when **Autocomplete → LSP** is enabled; the "⚡ Diagnostics" tab in the bottom panel lists the result and open documents show red/yellow underlines |
| **Hover** (documentation) | Automatic: resting the mouse over an identifier in a code file with **Autocomplete → LSP** enabled shows a tooltip anchored to the pointer (after a short debounce, first 16 lines; markdown is simplified for readability). **Build&Run → LSP Hover Info** still opens the full hover text in the Plugins panel for any document |
| **Go to definition** | `Ctrl+F12` or Build&Run → Go to Definition; when the server has no direct definition it falls back to declaration, type definition and implementation |
| **Call hierarchy** | **Build&Run → Gerarchia chiamate (LSP)** shows incoming and outgoing calls in a clickable popup |
| **Type definition / Implementation** | **Build&Run → Vai alla definizione del tipo (LSP)** and **Vai all'implementazione (LSP)** jump directly to the type or implementation locations |
| **File rename integration** | Renaming a file from the file browser sends `workspace/willRenameFiles` before the rename, applies the returned edits (e.g. updated imports), then notifies `workspace/didRenameFiles`; the file on disk and open tabs are updated together |
| **Inlay hints** | With **Autocomplete → LSP** enabled, `textDocument/inlayHint` results (type/parameter hints) are shown as dim end-of-line annotations; toggle with `lsp/inlay_hints` |
| **Show references** | `Shift+F12` |
| **Rename symbol** | `Shift+F6` → enter new name |
| **Format document (LSP)** | `Ctrl+Alt+Shift+F` (Build menu) — distinct from internal **Text → Format Document** (`Alt+Shift+F`) and external format (`Ctrl+Alt+Shift+D`) |
| **Code actions** | `Ctrl+.` or the editor context menu → **Azioni rapide (LSP)…** (shown when an LSP server is active for the document) — text edits are applied and server commands are executed with `workspace/executeCommand`; edits returned directly or sent through `workspace/applyEdit` are applied to open documents and files, including `documentChanges` create/rename/delete file operations (confined to the project) |
| **Document symbols** | With **Autocomplete → LSP** enabled, the Function List uses the server's `textDocument/documentSymbol` result (hierarchical tree, hidden kinds respected) instead of the regex presets; Goto Anything also lists current-file code symbols |
| **Semantic highlighting** | With **Autocomplete → LSP** enabled, code files request `textDocument/semanticTokens/full` (debounced after edits and on tab switch) and overlay the server's semantic classification on the lexer colours (functions, methods, types, properties, parameters, macros, decorators, etc.) |
| **Completion on demand** | `Ctrl+Space` always requests LSP completion when a server exists; with **Autocomplete → LSP** enabled, LSP items are also requested while typing (including immediately after `.`, `->`, `::`, `/` and quotes in code files, so member and path completion opens without a prefix) and shown before local words in code files. The popup prefixes items with kind icons (function, method, field, class, module, keyword, snippet…). Snippet completions (`insertTextFormat = 2`) are expanded with tab stops, and `additionalTextEdits` (auto-import and similar edits) are applied together with the insertion |
| **Signature help** (parameter hints) | Automatic while typing `(` or `,` in code files with **Autocomplete → LSP** enabled: the status bar shows the signature, the active parameter and the first documentation line |

Current LSP limits: inlay hints are rendered as end-of-line annotations rather than inline in the text, `workspace/willRenameFiles` is only sent for renames performed inside the file browser (not external renames), and `workspace/symbol` results are capped at 200.

---

## 21. AI Assistant

The AI Assistant plugin (activatable from Plugin Manager) adds a chat-first dock panel: a compact header with provider, model and icon buttons, the conversation filling the panel, and a fixed composer at the bottom.

**Open:** `Ctrl+Alt+A` or menu Plugins → AI Assistant.

The last provider and model you chose are remembered and restored when OxiPad restarts, even if the panel was already open. If you type a message without picking any of the suggestions under *How can I help?*, it is treated as **Ask about the file**: the active file is attached as context (unless the message already contains a code block or is a slash command). **When text is selected in the editor, only the selected text is attached instead of the whole file**; deselect to send the whole document again. The explicit **📄 Ask about file** action always attaches the whole file, while **Ask about selection** and quick actions use the selection when present. Until you say otherwise the chat keeps working on that file: it is attached to the first message and again only when you switch file, edit it or change the selection. Switching to another document attaches the new file on the next message, but the conversation history remains: to start over without closing the panel use the **🗑** button in the header (tooltip **Pulisci chat**) or type `/clear` (aliases `/reset`, `/new`); this clears history, file context, queued messages, pending edits and thoughts. The full conversation history is always sent to the model.

When the active tab is a **spreadsheet/CSV**, the same context attaches the current sheet as CSV (headers and raw cell contents, including formulas), with the sheet name and active cell; the prompt asks the model to return a single ```csv block with the updated table. **⬇ To file** applies that CSV or Markdown table to the active sheet (replacing its contents, undoable with `Ctrl+Z`).

### Supported Providers

| Provider | Main Models | API Key |
|---|---|---|
| **Anthropic (Claude)** | Dynamic list from the inserted key | console.anthropic.com |
| **OpenAI (ChatGPT)** | GPT-5, GPT-4.1/4o and o-series models | platform.openai.com |
| **Google Gemini** | Gemini 2.5 and earlier models | aistudio.google.com |
| **DeepSeek** | DeepSeek V4, including thinking | platform.deepseek.com |
| **Ollama (local)** | Dynamic list from installed models | none (local) |
| **LlamaCPP (local)** | Models from a `llama-server` instance | none (local) |

> **Note for Anthropic:** a *Claude Pro* subscription (claude.ai) gives access to the web chat. The API requires separate credit from console.anthropic.com.

> **Dynamic model list:** for cloud providers and local servers, the model combo updates automatically by querying the API when the provider is selected. The **↻** button in the header forces a manual refresh. If the provider is unreachable, the default static list is shown.

### Configuration

1. Open the panel with `Ctrl+Alt+A`
2. Click **⚙** in the header to open settings
3. Paste the API key for the desired provider
4. Select provider and model from the two header selectors; the model list updates automatically with models available for the inserted key

If HTTPS requests fail behind a local proxy or a network with a private CA (for example `invalid peer certificate: UnknownIssuer`), enable **Ignora verifica certificato TLS (proxy/rete locale)** in **⚙** (`ai/insecure_tls`, off by default). This disables certificate verification for AI requests only (chat, streaming and model refresh); use it only with trusted proxies/networks.

### Layout

- **Header:** provider selector, model selector, **↻** reload models, **⚙** AI settings, and **🗑** clear chat / start a new chat.
- **Conversation:** fills the panel; user messages are right-aligned bubbles, assistant answers are selectable text by default (drag to select, `Ctrl+C` or right-click → **Copia selezione** / **Copia risposta** / **Seleziona tutto**), and warnings appear as banners. Enable **Options ▾ → Risposte Markdown formattate** to render assistant answers as formatted Markdown instead (not selectable). With an empty chat a welcome screen offers starter suggestions (ask about file/selection, Explain, Refactor, Docstring, Fix bug).
- **Latest answer actions:** **📋 Copy**, **↻ Regenerate**, **⬇ To file**, **↔ Diff**, and **📄 New tab** appear directly under the latest assistant answer.
- **Composer:** fixed at the bottom with the message box, **＋** add context, **📎** attach file, **⚡ Actions** quick-action menu, token/cost estimate, **Options ▾**, and the **Send** / **⏹ Stop** button. `Ctrl+Enter` sends.

### Usage

| Action | How |
|---|---|
| Ask about current file | Empty-state **📄 Ask about file** suggestion, context menu, or **＋** in the composer to add the document |
| Ask about selection | Select text → **✏ Ask about selection** suggestion or context menu |
| Quick actions | Starter cards in the empty chat or **⚡ Actions** in the composer (Explain, Refactor, Docstring, Fix bug, Optimize, Unit tests, Review, Translate comments) |
| Context menu | Right-click in editor → 🤖 Ask AI |
| Options | **Options ▾** above the composer: Extended Thinking, Inline edit, Formatted Markdown responses, System prompt |
| System prompt | Open **Options ▾** → **▶ System prompt** to customize behavior |
| Extended Thinking | Available on reasoning-capable models, including Claude Opus and DeepSeek V4 Pro; enable it in **Options ▾** |
| Send message | `Ctrl+Enter` or **Send** button; while streaming the button becomes **⏹ Stop** |
| Attachments | **📎** button in the composer attaches text files or images (image support depends on the provider); queued images can be removed above the message box |
| Slash commands | `/explain /fix /refactor /doc /test /review /optimize /file` in the message box; `/clear` (aliases `/reset`, `/new`) starts a fresh chat and clears the previous file context without closing the panel |
| Local manual assistant | `/help <argomento>` (or `/oxipad <argomento>`) searches the built-in OxiPad manual and answers locally without calling the AI provider |
| Local tools | `/goto <line>` jumps in the active editor, `/find <text>` searches the document, `/build` starts the build, `/replace <old> => <new>` prepares a diff preview with **▶ Applica** / **✕** confirmation |
| External ACP agent | `/acp <prompt>` runs an Agent Client Protocol command configured in ⚙ (**ai/acp_command**, e.g. `opencode acp`) over stdio JSON-RPC and streams the reply back into the chat |
| Message queue | While a response is streaming, new messages are queued (**Svuota coda** clears them) and sent automatically when the current generation ends; approvals granted with **Sempre** are persisted in `ai/git_allowed` and actions are recorded in the `ai/audit_log` list |
| Response | Status line shows elapsed time, token usage, cost and speed; copy, regenerate, apply or diff the latest answer from the buttons under it |

### Editor Interaction

| Element | Function |
|---|---|
| **Inline edit** *(Options ▾ checkbox)* | If active, after sending the AI response replaces the selected text in the editor (or the entire file if nothing is selected) |
| **⬇ To file** *(under the latest answer)* | Applies the last AI response to the active editor, or to the active spreadsheet as CSV/Markdown table (undoable with `Ctrl+Z`); if the response contains a code block, it is extracted automatically |
| **📄 New tab** *(under the latest answer)* | Opens the last AI response in a new empty tab |
| **📋 Copy** *(under the latest answer)* | Copies the original Markdown response, preserving code, LaTeX, indentation, and line breaks |
| **Select / copy part of an answer** | Drag over the assistant response text and press `Ctrl+C`, or right-click it for **Copia selezione** / **Copia risposta** / **Seleziona tutto** |
| **↔ Diff** *(under the latest answer)* | Shows changes before applying a response to the editor |

### Thoughts Panel

When using Extended Thinking (Anthropic) or an Ollama model with `<think>` tags, a collapsible **Thoughts** entry appears under the latest answer and expands into an italic transcript. It hides automatically with "Clear chat".

### Streaming

Claude (Anthropic) responds in streaming: text appears progressively as it is generated. Other providers show the complete response when finished.

---

## 22. Spreadsheet

The Spreadsheet plugin opens CSV, TSV, XLSX, XLSM, XLS, and ODS files in a dedicated tab with editing, sorting, filtering, formulas, and chart features.

### Opening Files

Files with extensions `.tsv`, `.xlsx`, `.xlsm`, `.xls`, `.ods` are automatically opened as a spreadsheet when you open them with **File → Open**, drag them into the editor, or they are reopened from the previous session. For `.csv` files, OxiPad first asks whether to open them as **plain text** or use the **Spreadsheet plugin**. The same choice is shown for CSV files dragged into the editor; opening a file through **Plugins → Spreadsheet → Open spreadsheet...** uses the plugin directly.

You can also use **Plugins → Spreadsheet → Open spreadsheet...** to choose the file manually.

**CSV/TSV: Import Wizard**
When loading a CSV or TSV file for the first time, a wizard appears with:
- Column separator choice: `,` `;` `\t` `|` `\` space or custom
- "First row as header" checkbox
- Text encoding combo (UTF-8, Latin-1, Windows-1252, ...), auto-detected by the built-in detector
- Raw text preview (first 15 rows) and real-time updated table preview

**File → Export as… with a CSV/spreadsheet active:** the chooser offers **Excel XLSX** and writes the current sheet (all its sheets, preserving formulas) as an `.xlsx` workbook, without using external tools.

**Multi-sheet files (XLSX/XLS):**
If the file contains more than one sheet, a sheet selection dialog is shown before loading.

### Interface

```
[ filename.xlsx ]  [+ Row] [+ Column] [− Sel. column] [− Sel. rows] [🔍 Filter] [💾 Save] [📤 Export] [📊 Chart]
[ fx ▾ ] [ A1 ] [ formula bar .............................................. ]
───────────────────────────────────────────────────────────────────────────────
   A  Name      B  Age      C  City
1  Mario        30          Rome
2  Anna         25          Milan
───────────────────────────────────────────────────────────────────────────────
[ Status: Selection 2r×3c | Sum: 55 | Avg: 27.5 | Min: 25 | Max: 30 ]
[ Sheet1 ] [ Sheet2 ] [ Sheet3 ]     ← sheet bar (if multi-sheet)
```

**Column headers:** each column shows the Excel-style letter (A, B, C, ... Z, AA, AB, ...) followed by the header name, so you can build formulas like `=SUM(A1:A10)` knowing exactly which letter corresponds to which column.

**Formula bar (fx):**
- The box on the left shows the current cell address (e.g. `B3`)
- The text bar shows the raw cell content: if it is a formula, shows `=SUM(A1:A5)` instead of the computed result
- The bar is **editable**: click on a cell, type or edit the content/formula, press **Enter** to confirm, **Esc** to cancel

**"fx ▾" button:** opens a cascading menu with all available functions grouped by category. Each entry has a tooltip with signature and example. Clicking a function inserts the template (e.g. `=SUM(`) into the formula bar at the cursor position.

**Sheet bar** (visible only for multi-sheet files): buttons at the bottom of the widget to switch between sheets without reopening the file. The active sheet is highlighted.

### Formulas

Formulas start with `=`. Type them in the cell or in the formula bar.

#### Guided Entry

1. Click on the destination cell
2. Click on the formula bar (or start typing `=` directly in the cell)
3. Type the formula: `=SUM(` or use **fx ▾** to choose the function from the menu
4. **Click-to-insert-reference:** while typing a formula (text starts with `=`), click on another cell to automatically insert its coordinates (e.g. `B3`) in the formula bar at the cursor position; the selection remains on the original cell, and the formula will be confirmed there.
5. Press **Enter** to confirm

#### Cell References

| Syntax | Meaning |
|---|---|
| `A1` | Cell column A, row 1 |
| `$A$1` | Absolute reference |
| `A1:B5` | Range from A1 to B5 |

#### Operators

| Operator | Meaning | Example |
|---|---|---|
| `+` `-` `*` `/` | Arithmetic | `=A1+B1*2` |
| `^` | Power | `=A1^2` |
| `&` | Concatenate strings | `=A1&" "&B1` |
| `=` `<>` `<` `>` `<=` `>=` | Comparison | `=A1>0` |

#### Available Functions

> Function names are in **English**.

**Math**

| Function | Description | Example |
|---|---|---|
| `SUM(range)` | Sum | `=SUM(A1:A10)` |
| `AVERAGE(range)` | Average | `=AVERAGE(B1:B5)` |
| `MIN(range)` | Minimum | `=MIN(C1:C100)` |
| `MAX(range)` | Maximum | `=MAX(C1:C100)` |
| `COUNT(range)` | Numeric cells | `=COUNT(A1:A50)` |
| `COUNTA(range)` | Non-empty cells | `=COUNTA(A1:A50)` |
| `ABS(n)` | Absolute value | `=ABS(A1)` |
| `ROUND(n, dec)` | Round | `=ROUND(A1,2)` |
| `SQRT(n)` | Square root | `=SQRT(A1)` |
| `INT(n)` | Integer part | `=INT(3.7)` → 3 |

**Text**

| Function | Description | Example |
|---|---|---|
| `LEN(text)` | String length | `=LEN(A1)` |
| `CONCAT(...)` | Join strings | `=CONCAT(A1," ",B1)` |
| `UPPER(text)` | Uppercase | `=UPPER(A1)` |
| `LOWER(text)` | Lowercase | `=LOWER(A1)` |
| `TRIM(text)` | Remove spaces | `=TRIM(A1)` |
| `LEFT(text,n)` | First n characters | `=LEFT(A1,3)` |
| `RIGHT(text,n)` | Last n characters | `=RIGHT(A1,4)` |
| `MID(text,start,n)` | Substring | `=MID(A1,2,5)` |

**Logic**

| Function | Description | Example |
|---|---|---|
| `IF(cond,true,false)` | Condition | `=IF(A1>0,"positive","negative")` |

#### Formula Errors

| Code | Cause |
|---|---|
| `#DIV/0!` | Division by zero |
| `#REF!` | Circular reference |
| `#NAME?` | Unrecognized function |
| `#ERROR` | Generic syntax error |

Cells containing formulas are displayed in light blue; the fx bar always shows the raw formula (`=SUM(A1:A5)`) while the cell shows the computed result.

#### Fill Handle (Drag to Copy Formulas)

The selected cell or range shows a small blue **fill handle** at its bottom-right corner. Drag it down, right, up or left (also diagonally) to repeat the source range into the adjacent cells like Excel/LibreOffice Calc: formulas are copied with their relative references shifted for each destination cell (for example `=A1+B1` dragged down becomes `=A2+B2`, `=A3+B3`), while `$` anchors (`$A$1`, `A$1`, `$A1`) stay fixed. Strings in formulas are left untouched, constant values are copied as-is, and the filled cells are highlighted while dragging. `Esc` cancels the drag; the operation is one undo step (`Ctrl+Z`).

### Sorting

- **Click on column header**: sorts by that column (first click ASC ↑, second DESC ↓, third removes sorting)
- **Shift+Click**: adds the column to multi-column sorting; arrows in the header show priority (↑1, ↓2, ...)
- Sorting distinguishes numeric values from text

### Search (`Ctrl+F`) and Filter

Press `Ctrl+F` (or the **Cerca** button) to open the spreadsheet search bar. Typing highlights every matching visible cell, jumps to the first match when the current cell does not match, and shows the number of occurrences; **▶** / **Enter** selects the next match (wrapping), **◀** selects the previous one, and `F3` / `Shift+F3` work through the global shortcut route too. `Esc` or **✕** closes the search and clears the highlights; the search is case-insensitive and covers cell values across all columns (and only rows visible through the active filter, if any).

The separate **Filtro** button toggles the filter bar: choose a column (or "All") and type the text to keep only matching rows. The counter shows how many rows match out of the total. **✗ Pulisci** removes the filter.

### Cell Editing

- **Double-click** or **any key** on a cell starts inline editing
- **Enter** / **Tab** confirm and move to the next cell
- **Esc** cancels editing
- **Drag column header**: moves the column to another position
- **Drag row header**: moves the row to another position
- **Right-click on column header** → "Rename column..." or "Delete column"

### Row/Column Operations

| Button | Function |
|---|---|
| **+ Row** | Inserts an empty row below the last selected |
| **+ Column** | Adds an empty column to the right |
| **− Sel. column** | Deletes the columns of the selected cells |
| **− Sel. rows** | Deletes selected rows |

### Status Bar

Shows statistics on the current selection: size (`Nr × Nc`), Sum, Average, Min, Max, numeric value count. Updates automatically as the selection changes.

### Charts

Select the cells to display, then click **📊 Chart**. In the chart window:

- Choose the type: **Bar**, **Line**, **Pie**
- If the first column of the selection is not numeric, it is used as X-axis labels; subsequent columns are the series
- If all columns are numeric, the X-axis uses row numbers
- The pie chart uses only the first numeric series (max 12 values)
- **💾 Save image...** exports the chart as PNG, SVG, or PDF

> Charts are rendered by the built-in Rust code; no extra dependency is required.

### Save and Export

| Action | Shortcut / button |
|---|---|
| Save (same format) | `Ctrl+S` or **💾 Save** |
| Save as / Export to another format | **📤 Export/Save as...** |

**Supported formats for reading:** CSV, TSV, XLSX, XLSM, XLS (read-only), ODS
**Supported formats for writing:** CSV, TSV, XLSX, ODS

The "Save as" dialog automatically updates the suggested extension when you change the format filter. For `.xls` (legacy read-only format) files, saving in XLSX is automatically proposed.

**Required dependencies:**

| Format | Library | Installation |
|---|---|---|
| XLSX / XLSM / ODS (read + write), XLS (read-only), CSV encoding detection | built-in Rust spreadsheet engine (`oxi-spreadsheet`) | — (no Python libraries) |

---

---

## 23. Rich Text Editor

### Conversions and plugin output

Rich Text conversions (**Plugins → Rich text**, or the **Markdown → HTML**, **Markdown → text**, **Markdown → DOCX** and **Markdown → LaTeX** entries at the bottom of the Markdown menu) run on the selection, or on the whole document when nothing is selected. Conversions that produce a report or converted text — Markdown → HTML, Markdown → text, HTML → text, RTF → text — open a result dialog where the output is selectable (Ctrl+C works), **Copia output** copies the whole text to the clipboard and **Salva** writes it to a file (default name taken from the active document, with `.html` for HTML output and `.txt` otherwise). Document replacements (plain text → HTML) are applied directly to the editor and can be undone with Undo. **Markdown → DOCX** and **Markdown → LaTeX** save the whole active document through the native `oxi-build` converter in Rust, independently of pandoc. **File → Export as…** on a Markdown document uses the same native converter for DOCX, ODT and LaTeX (HTML remains the built-in renderer): headings, bold/italic/strikethrough, inline code, links, lists (including nested and ordered start values), tables (padded cells, bold header), quotes, fenced code blocks, images (local images embedded in DOCX) and horizontal rules are preserved.

### LyX documents (`.lyx`)

LyX files open as editable text documents (with XML-style highlighting for the LyX markup) and keep their original LyX format when saved. **File → Export as… → LaTeX (.tex)** converts the active `.lyx` document with the built-in native converter (document class, preamble, sections, lists, quotes, verbatim, emphasis/bold/typewriter, formulas, labels/refs/citations, includes, graphics, footnotes, URLs, floats with captions and raw ERT) without requiring pandoc. There is no Jodit/WebEngine WYSIWYG editor in the Rust build: documents are edited as text, and rich formats go through **File → Generate PDF / Export as…** (DOCX/ODT exports are produced by the built-in exporters and embed local PNG/JPEG/GIF/BMP/WebP images resolved against the source folder; remote or unreadable images keep their alt-text placeholder). Opening a `.docx`/`.odt` for editing as rich text is **not** supported — convert to Markdown/HTML first. (The old Python build's Jodit-based editor was dropped in the Rust rewrite.)

---

## 24. Advanced search

The **Advanced search** plugin (`Ctrl+Alt+F`, or **Plugins → Advanced search**) opens a dedicated dock panel with one search bar for the document, the current selection or a folder. When the 10 000-result limit is reached, **Carica altri** raises the limit by another 10 000 and reruns the current search. The Build panel **Log** tab also has a **Filtra log** field to show only output lines containing the typed text. In Find in Files, files open in tabs are searched first using their in-memory contents. The panel does not open automatically during a normal search: it must be activated explicitly.

### Search Bar and Scope

A single query bar replaces the old separate document/file forms. Choose the **scope** next to the mode: **Document**, **Selection** or **Folder**. In **Folder** scope the path, glob, **Recursive**, **Hidden** and **Exclude** fields appear, and the search button becomes **Search in files**. Files currently open in editor tabs are visited first so results from the working set appear sooner. The `?` button shows a short syntax reminder for the current mode; the summary row under the options lists the active criteria.

A search on a file is never launched automatically by typing: the automatic search and automatic refresh apply only to the document/selection scope.

### Search Modes

| Mode | Syntax | Behavior |
|---|---|---|
| **TEXT** (default) | space-separated words | implicit AND; prefix `-` or `!` for NOT (e.g. `jira -bug` → lines with "jira" but without "bug"); `"exact phrase"` searches a literal phrase with spaces; `\` escapes the next character (for example `\-foo`) |
| **Regex** | Python regular expression | full `re` syntax, evaluated line by line |
| **LIKE (SQL)** | SQL LIKE syntax | `%` = any sequence, `_` = single character (within a line) |

Additional options: **Aa** (case-sensitive) and **\b** (word boundaries).

### Automatic Search and Refresh

**Auto search** is enabled by default: the document/selection search starts 300 ms after you stop typing (debounce) and re-runs immediately whenever the mode or an option changes. **Update results automatically** is also enabled by default and recalculates the current document search after an edit, with a 300 ms debounce; file-system searches are not relaunched automatically. Both options are persisted.

### History and Saved Searches

The ▾ button lists saved searches (★) and the last 20 recent searches; each entry stores the full query **and** its mode, case and word options. **★** saves the current query and options as a favourite; picking any entry restores all its parameters and runs it again. **Clear history** removes the recent list only.

### Result Tree

Results are grouped by file. A single click on a row navigates directly to that position in the document. The blue header row shows the search parameters and statistics; clicking a header restores its parameters in the search fields. With a result selected, `↑`/`↓` move the selection, `Home`/`End` go to the first/last row, `Enter` activates the row and `F4`/`Shift+F4` jump to the next/previous occurrence.

### Result Queue

The **+ Queue** checkbox: when enabled, each new search is added to the tree without clearing previous ones, creating a visual search history. An automatic refresh replaces only the current group, preserving earlier history.

### Inline Filter

A live filter field over the already-populated tree, supporting the same three modes (TEXT/regexp/LIKE). The filter changes what is visible and is also respected by **Replace in all files**: only results visible in the tree are replaced.

### File Search Exclusions

The folder search inherits the Find in Files exclusions (`.git`, `node_modules`, `__pycache__`, virtualenvs, …) and also skips `target`. The **Exclude** field accepts extra globs separated by spaces or commas (`*.log`, `vendor`, `dist/**`); a pattern without `/` matches file or folder names, one with `/` matches the path relative to the search folder.

### Replace

The **Replace with:** field is always visible. **Replace selected** replaces the selected occurrence, **Replace all** operates on the document that produced the current result group, and **Replace in all files** writes to disk the files of the current file-search group that still have visible results. Replacement follows the same line-by-line semantics as the search:

- in TEXT mode, only lines satisfying all AND/NOT words are modified (the first positive term is the replaced pattern);
- anchors `^`/`$` and LIKE `%` stay on the current line and never cross line endings;
- line endings (LF/CRLF) are preserved;
- in Regex mode the replacement accepts Python group references `\1`, `\2`, … (the same engine used by `oxipad.search`).

Replacing in files asks for confirmation with the number of files, skips open documents with unsaved changes, writes atomically and can be stopped with **■ Stop**. Replacing in the document can be undone with the editor's Undo.

### Context Menu

Right-click on a result row: copy line text, position, all occurrences, or CSV; navigate previous ▲ / next ▼ occurrence.

---

## 25. Terminal

The **Terminal** bottom-panel tab (View → Bottom Panel → Terminal, `Ctrl+Shift+``) is a persistent PTY shell rendered by a real VT emulator (`alacritty_terminal`, the same engine family as Zed): alternate screen, scrollback, colours and cursor shapes included. It syncs to the active file's directory on tab change, runs any interactive program (vim, Python REPL, ssh, git, compilers), and **Tools → Open Terminal Here** opens it in the current folder. **Tools → Preferences → Build** can instead point “Open Terminal Here” at an external terminal (preset list or custom command with `{DIR}`). Build profiles keep their own streamed output (optionally PTY/interactive via the panel toggle); terminal builds keep piped stdout with `/dev/null` stdin. No external dependency is needed for the internal terminal.

---

## 26. Vim Mode

Vim mode is **disabled by default**. Enable it in **Preferences -> Editor -> Enable Vim mode**. It only changes text-editor input: menus, application shortcuts, and standard editing behavior remain unchanged while it is disabled.

The status bar shows `NORMAL`, `INSERT`, or `VISUAL` for the active tab.

- **Normal**: movement with `h`, `j`, `k`, `l`, `w`, `b`, `0`, `$`, `gg`, `G`; insertion with `i`, `a`, `I`, `A`, `o`, `O`; editing with `x`, `dd`, `cc`, `yy`, `p`, `P`, `u`, `Ctrl+R`, and repeat with `.`.
- **Visual**: `v` selects characters and `V` selects lines; `y`, `d`, and `c` apply to the selection.
- **Text objects**: operators work with words and delimiters, for example `ciw`, `di"`, `da(`, and `ci{`.
- **Registers**: `"ay` stores copied text in register `a`; `"ap` pastes it. The unnamed register remains synchronized with the system clipboard.
- **Jump list**: `Ctrl+O` and `Ctrl+I` navigate positions visited with `G`, `gg`, and `:goto`.

Press `:` in `NORMAL` mode to open the Vim command prompt, which shows examples of the available commands. The prompt already displays `:`, so enter either `!pwd` or `:!pwd`; both forms are accepted. Available commands are `:w`, `:q`, `:wq`, `:e path`, `:set wrap`, `:set nowrap`, and `:goto number`.

`:!command` runs a shell command in the current file's directory after confirmation, for example `:!chmod 666 filename.txt`. Its outcome and any output are always shown. When text is selected in the editor, the same command receives the selection as standard input; its output is previewed and replaces the selection only after confirmation. This is useful for `:!sort` or `:!awk '{print toupper($0)}'`. The command has the current user's permissions, so use only trusted commands.

---

## 27. Complete Menu Index (Appendix A)

Every top-level menu and submenu, with each entry. Shortcuts are the ones bound in `crates/oxi-desktop/src/menu.rs` (customizable via the Shortcut Editor; a shortcut profile may rebind them — section 19). “✓” = checkable item. Entries marked **Rust extra** exist in the Rust menu but not in the legacy `fixtures/ui/menubar.json` export (507 unique paths including the 13 top-level menus, pinned by `fixtures/ui/parity.tsv`: 460 `ok`, 4 `non-applicabile`). Dynamic entries (recent files, open tabs, encodings, dictionaries, build profiles, saved macros, plugins, user languages) are one menu item per element.

### File

| Entry | Shortcut | Notes |
|---|---|---|
| New | `Ctrl+N` |  |
| New from Template | `` |  |
| New from Template > Python | `` |  |
| New from Template > HTML | `` |  |
| New from Template > Markdown | `` |  |
| New from Template > Bash | `` |  |
| New from Template > C/C++ | `` |  |
| New from Template > JavaScript | `` |  |
| New from Template > LaTeX | `` |  |
| New from Template > LaTeX > article | `` |  |
| New from Template > LaTeX > beamer | `` |  |
| New from Template > LaTeX > report | `` |  |
| Open... | `Ctrl+O` |  |
| Open Selected File | `Ctrl+Shift+O` |  |
| Recent Files | `` |  |
| Recent Files > No results found for "". | `` |  |
| Save | `Ctrl+S` |  |
| Save As... | `` |  |
| Save All | `Ctrl+Shift+S` |  |
| Reload from Disk | `Ctrl+Shift+R` |  |
| Diff with saved file | `` |  |
| Restore As | `` |  |
| Restore As > Reload from Disk | `` |  |
| Restore As > Recent Files | `` |  |
| Properties | `Ctrl+Shift+V` |  |
| Page Setup | `` |  |
| Print... | `Ctrl+P` |  |
| Print Preview | `` |  |
| Generate PDF | `` |  |
| Export as… | `` |  |
| Close | `Ctrl+W` |  |
| Close Others | `` |  |
| Close All | `Ctrl+Shift+W` |  |
| Quit | `Ctrl+Q` |  |
| **Rust extra:** Local History… (requires a path on disk) | | |
| **Rust extra:** Clear Recent Files (in Recent Files submenu, when non-empty) | | |
| **Rust extra:** Templates: Rust, Typst (plus LaTeX article/beamer/report) | | |

### Edit

| Entry | Shortcut | Notes |
|---|---|---|
| Undo | `Ctrl+Z` |  |
| Redo | `Ctrl+Y` |  |
| Cut | `Ctrl+X` |  |
| Copy | `Ctrl+C` |  |
| Paste | `Ctrl+V` |  |
| Delete | `Del` |  |
| Select All | `Ctrl+A` |  |
| Copy File Path | `` |  |
| Copy File Name | `` |  |
| 🖊  Multi-cursor | `` |  |
| 🖊  Multi-cursor > Select Next Occurrence | `Ctrl+D` |  |
| 🖊  Multi-cursor > Select All Occurrences | `Ctrl+Shift+D` |  |
| 🖊  Multi-cursor > Add Cursor Above | `Ctrl+Alt+Up` |  |
| 🖊  Multi-cursor > Add Cursor Below | `Ctrl+Alt+Down` |  |
| 🖊  Multi-cursor > Insert Incremental Numbers | `Ctrl+Alt+Shift+C` |  |
| 🖊  Multi-cursor > Remove Extra Cursors | `Esc` |  |
| **Rust extra:** Duplicate Line | | |
| **Rust extra:** Delete Line (Ctrl+Shift+K) | | |
| **Rust extra:** Move Line Up | | |
| **Rust extra:** Move Line Down | | |

### Text

| Entry | Shortcut | Notes |
|---|---|---|
| Bold | `Ctrl+B` |  |
| Italic | `Ctrl+I` |  |
| Strikethrough | `Ctrl+Shift+X` |  |
| Wrap in Environment... | `Alt+E` |  |
| Toggle Comment | `Ctrl+E` |  |
| Comment Line(s) | `` |  |
| Uncomment Line(s) | `` |  |
| Align Table | `Alt+T` |  |
| Convert to table | `` |  |
| Convert to table > Markdown | `Ctrl+Alt+T` |  |
| Convert to table > LaTeX tabularx | `` |  |
| Increase Indent | `Ctrl+Shift+I` |  |
| Decrease Indent | `Ctrl+U` |  |
| Smart Indent | `` |  |
| Trim Trailing Whitespace | `` |  |
| Convert Tabs to Spaces | `` |  |
| Convert Spaces to Tabs | `` |  |
| Column Editor… | `Alt+C` |  |
| Join Lines | `` |  |
| Insert Line Break | `` |  |
| Wrap Lines/Block | `` |  |
| UPPERCASE | `` |  |
| lowercase | `` |  |
| Title Case | `` |  |
| iNVERT cASE | `Ctrl+Alt+U` |  |
| Insert Date/Time | `` |  |
| Format Document | `Alt+Shift+F` |  |

### Lines

| Entry | Shortcut | Notes |
|---|---|---|
| Sort Lines... | `` |  |
| Sort Lines Ascending | `` |  |
| Sort Lines Descending | `` |  |
| Sort by Length (↑) | `` |  |
| Sort by Length (↓) | `` |  |
| Sort Randomly | `` |  |
| Remove Duplicate Lines (Sorted) | `` |  |
| Remove Duplicate Lines (Ordered) | `` |  |
| Remove Unique Lines | `` |  |
| Keep Unique Lines | `` |  |
| Remove Empty Lines | `` |  |
| Remove Whitespace Lines | `` |  |
| Remove Every Nth Line... | `` |  |

### Search

| Entry | Shortcut | Notes |
|---|---|---|
| Command list... | `Ctrl+Shift+P` |  |
| Go to... (file, line, symbol) | `Ctrl+Shift+G` |  |
| Quick Search... | `Ctrl+F` |  |
| Find... | `Ctrl+Shift+F` |  |
| Find Next | `F3` |  |
| Find Previous | `Shift+F3` |  |
| Replace... | `Ctrl+H` |  |
| Find & Replace in Directory... | `Ctrl+Alt+F` |  |
| Find & Replace in Open Documents | `Ctrl+Shift+H` |  |
| Go to Line... | `Ctrl+G` |  |
| Go to Match (bracket/environment) | `Ctrl+]` |  |
| Toggle Bookmark | `Ctrl+F2` |  |
| Next Bookmark | `F2` |  |
| Previous Bookmark | `Shift+F2` |  |
| Clear All Bookmarks | `` |  |
| **Rust extra:** Incremental Search (checkable, Ctrl+Shift+F2) | | |
| **Rust extra:** Automatic Word Highlight (checkable) | | |
| **Rust extra:** Highlight in Red/Green/Blue/Orange/Purple (Ctrl+1…Ctrl+5) | | |
| **Rust extra:** Remove All Marks (Ctrl+0 — shared with Zoom Reset, see section 5) | | |
| **Rust extra:** Replace in Files… | | |

### View

| Entry | Shortcut | Notes |
|---|---|---|
| Toolbar | `` | ✓ checkable |
| Customize Toolbar… | `` |  |
| Quick Search Bar | `` | ✓ checkable |
| Language Toolbar (LaTeX/Markdown) | `Ctrl+Shift+L` | ✓ checkable |
| Status Bar | `` | ✓ checkable |
| Line Numbers | `` | ✓ checkable |
| Fold Margin | `` | ✓ checkable |
| Show Whitespace | `` | ✓ checkable |
| Show line endings | `` | ✓ checkable |
| Minimap | `` | ✓ checkable |
| Minimap: hover preview | `` | ✓ checkable |
| Build & Terminal Panel | `Ctrl+`` | ✓ checkable |
| Terminal | `Ctrl+Shift+`` |  |
| File Browser | `Ctrl+Shift+E` | ✓ checkable |
| Project Manager | `` | ✓ checkable |
| Character Panel | `` | ✓ checkable |
| Global LaTeX References | `` | ✓ checkable |
| Show/Hide Preview | `F12` | ✓ checkable |
| Zoom In | `Ctrl+=` |  |
| Zoom Out | `Ctrl+-` |  |
| Reset Zoom | `Ctrl+0` |  |
| Split View | `` |  |
| Split View > Split View (Left/Right) | `Ctrl+Alt+2` |  |
| Split View > Split View (Top/Bottom) | `Ctrl+Alt+3` |  |
| Split View > Rotate Split | `Ctrl+Alt+R` |  |
| Split View > Move Tab to Other Panel | `Ctrl+Alt+M` |  |
| Split View > Sync Cursor Between Panels | `` | ✓ checkable |
| Split View > Sync Zoom Between Panels | `` | ✓ checkable |
| Split View > Close Split View | `Ctrl+Alt+1` |  |
| Split View > Close Panel | `Ctrl+Alt+W` |  |
| Focus Mode (Distraction-Free) | `F11` | ✓ checkable |
| Typewriter Mode (centered line) | `` | ✓ checkable |
| Plain Text Mode | `Ctrl+Alt+N` | ✓ checkable |
| Git Changes in Margin (gutter) | `` | ✓ checkable |
| Git Blame Inline (author per line) | `` | ✓ checkable |
| **Rust extra:** Breadcrumbs (checkable) | | |
| **Rust extra:** Enlarge Panel (checkable) | | |
| **Rust extra:** Dark Theme (checkable) | | |
| **Rust extra:** Side Panel submenu (12 left tabs + Show Side Panel + Side Panel on the Right) | | |
| **Rust extra:** Bottom Panel submenu (Build / Terminal / Clipboard / Data (CSV) radios) | | |
| **Rust extra:** Preview Panel (checkable) | | |
| **Rust extra:** Preview Position submenu (Right/Bottom/Left radios) | | |
| **Rust extra:** Function List (Ctrl+Alt+G) | | |
| **Rust extra:** Include List | | |
| **Rust extra:** JSON/XML Structure (Ctrl+Shift+J) | | |
| **Rust extra:** Git Changes in Margin (gutter) (checkable) | | |

### Document

| Entry | Shortcut | Notes |
|---|---|---|
| Word Wrap | `Alt+Z` | ✓ checkable |
| Auto Indent | `` | ✓ checkable |
| Auto-indent on Paste | `` | ✓ checkable |
| Auto-close Brackets/Quotes | `` | ✓ checkable |
| Spell Check | `F4` | ✓ checkable |
| Spelling Review... | `Shift+F4` |  |
| Smart typography | `` | ✓ checkable |
| Paragraph focus | `` | ✓ checkable |
| Dictionary Language | `` |  |
| Dictionary Language > Italiano | `` | ✓ checkable |
| Dictionary Language > English | `` | ✓ checkable |
| Dictionary Language > Deutsch | `` | ✓ checkable |
| Dictionary Language > Français | `` | ✓ checkable |
| Dictionary Language > Español | `` | ✓ checkable |
| Dictionary Language > Polski | `` | ✓ checkable |
| Indent Type | `` |  |
| Indent Type > Tab size (Tab) | `` | ✓ checkable |
| Indent Type > Use spaces instead of tabs | `` | ✓ checkable |
| Indent Width | `` |  |
| Read Only | `` | ✓ checkable |
| Write Unicode BOM | `` | ✓ checkable |
| Follow file (tail -f) | `` | ✓ checkable |
| Set File Type | `` |  |
| Set File Type > Auto | `` |  |
| Set File Type > Bash/Shell | `` | ✓ checkable |
| Set File Type > C# | `` | ✓ checkable |
| Set File Type > C/C++ | `` | ✓ checkable |
| Set File Type > CMake | `` | ✓ checkable |
| Set File Type > CSS | `` | ✓ checkable |
| Set File Type > Dart | `` | ✓ checkable |
| Set File Type > Diff | `` | ✓ checkable |
| Set File Type > Elixir | `` | ✓ checkable |
| Set File Type > Go | `` | ✓ checkable |
| Set File Type > HTML | `` | ✓ checkable |
| Set File Type > Haskell | `` | ✓ checkable |
| Set File Type > INI/Config | `` | ✓ checkable |
| Set File Type > JSON | `` | ✓ checkable |
| Set File Type > Java | `` | ✓ checkable |
| Set File Type > JavaScript | `` | ✓ checkable |
| Set File Type > Julia | `` | ✓ checkable |
| Set File Type > Kotlin | `` | ✓ checkable |
| Set File Type > LaTeX | `` | ✓ checkable |
| Set File Type > Lua | `` | ✓ checkable |
| Set File Type > Makefile | `` | ✓ checkable |
| Set File Type > Markdown | `` | ✓ checkable |
| Set File Type > PHP | `` | ✓ checkable |
| Set File Type > Python | `` | ✓ checkable |
| Set File Type > R | `` | ✓ checkable |
| Set File Type > Ruby | `` | ✓ checkable |
| Set File Type > Rust | `` | ✓ checkable |
| Set File Type > SQL | `` | ✓ checkable |
| Set File Type > Scala | `` | ✓ checkable |
| Set File Type > Swift | `` | ✓ checkable |
| Set File Type > TOML | `` | ✓ checkable |
| Set File Type > Plain Text | `` | ✓ checkable |
| Set File Type > TypeScript | `` | ✓ checkable |
| Set File Type > XML | `` | ✓ checkable |
| Set File Type > YAML | `` | ✓ checkable |
| Set File Type > reStructuredText | `` | ✓ checkable |
| Set Encoding | `` |  |
| Set Encoding > UTF-8 | `` | ✓ checkable |
| Set Encoding > UTF-8 BOM | `` | ✓ checkable |
| Set Encoding > UTF-16 LE | `` | ✓ checkable |
| Set Encoding > UTF-16 BE | `` | ✓ checkable |
| Set Encoding > ISO-8859-1 (Latin-1) | `` | ✓ checkable |
| Set Encoding > ISO-8859-15 | `` | ✓ checkable |
| Set Encoding > Windows-1252 | `` | ✓ checkable |
| Set Encoding > GB2312 | `` | ✓ checkable |
| Set Encoding > GBK | `` | ✓ checkable |
| Set Encoding > Big5 | `` | ✓ checkable |
| Set Encoding > KOI8-R | `` | ✓ checkable |
| Set Encoding > ASCII | `` | ✓ checkable |
| Set Line Ending | `` |  |
| Set Line Ending > LF (Unix) | `` | ✓ checkable |
| Set Line Ending > CRLF (Windows) | `` | ✓ checkable |
| Set Line Ending > CR (Mac) | `` | ✓ checkable |
| Clone Document | `` |  |
| Fold All | `` |  |
| Unfold All | `` |  |
| Remove Markers | `` |  |
| Remove Error Indicators | `` |  |
| Toggle task | `Ctrl+Alt+L` |  |
| Insert/update Markdown table of contents | `Ctrl+Shift+U` |  |
| Insert Markdown wikilink | `` |  |
| Show Markdown backlinks | `` |  |
| Word Count | `` |  |
| Word Frequency... | `` |  |
| Writing Goal... | `` |  |
| **Rust extra:** Next Language | | |
| **Rust extra:** Define User Language… | | |
| **Rust extra:** Reload User Languages | | |
| **Rust extra:** Remove Markers | | |
| **Rust extra:** Remove Error Indicators | | |
| **Rust extra:** Writing Goal… | | |
| **Rust extra:** Toggle Task (Ctrl+Alt+L) | | |

### Tools

| Entry | Shortcut | Notes |
|---|---|---|
| Record Macro | `` |  |
| Stop Recording | `` |  |
| Play Macro | `` |  |
| Run Macro N Times... | `` |  |
| Save Macro... | `` |  |
| Load Macro... | `` |  |
| Session Manager... | `` |  |
| Compare Files... | `` |  |
| Color Picker... | `` |  |
| Regular Expression Tester... | `` |  |
| Number Converter... | `` |  |
| Column Statistics… | `Ctrl+Alt+S` |  |
| Insert Placeholder Text (Lorem Ipsum)… | `` |  |
| Convert Text… | `` |  |
| Keyboard Shortcuts Editor... | `` |  |
| Reload Configuration | `` |  |
| Preferences... | `Ctrl+Alt+P` |  |
| Open Terminal Here | `` |  |
| **Rust extra:** Macro: Run Macro to End of File | | |
| **Rust extra:** Run Rhai Script… | | |
| **Rust extra:** Saved Macros submenu (every .json macro and .rhai script in macros/) | | |
| **Rust extra:** Convert Text… | | |
| **Rust extra:** Open Settings (file)… | | |
| **Rust extra:** Reload Configuration | | |

### Build/Run

| Entry | Shortcut | Notes |
|---|---|---|
| Run | `F5` |  |
| Compile | `F6` |  |
| Build | `F7` |  |
| Stop | `` |  |
| Build Profiles... | `F8` |  |
| Next error | `Alt+Down` |  |
| Previous error | `Alt+Up` |  |
| Clean LaTeX auxiliary files before compiling | `` | ✓ checkable |
| Clean LaTeX auxiliary files after compiling | `` | ✓ checkable |
| Keep the .synctex.gz file | `` | ✓ checkable |
| Clean auxiliary files now | `` |  |
| ⚡ Draft Mode (no PDF) | `` | ✓ checkable |
| Run LaTeX auxiliary tools automatically | `` | ✓ checkable |
| Auto-clean stale LaTeX auxiliary files and retry | `` | ✓ checkable |
| Build on Save | `` | ✓ checkable |
| Build while editing | `` | ✓ checkable |
| Build when project files change | `` | ✓ checkable |
| Unified Errors (LSP + Build) | `` | ✓ checkable |
| Go to Definition | `Ctrl+F12` |  |
| Find References | `Shift+F12` |  |
| Rename Symbol | `Shift+F6` |  |
| Format Document (LSP) | `Ctrl+Alt+Shift+F` |  |
| Show Diagnostics | `` |  |
| Build & View | `` |  |
| **Rust extra:** Active Profile: submenu (Automatic + one radio per profile) | | |
| **Rust extra:** SyncTeX: Show in PDF (LaTeX only) | | |
| **Rust extra:** LSP Completion (Ctrl+Space) | | |
| **Rust extra:** LSP Hover Info | | |
| **Rust extra:** LSP Code Actions… (Ctrl+.) | | |
| **Rust extra:** Project Tasks… | | |
| **Rust extra:** Esegui test al cursore | | |
| **Rust extra:** Esegui tutti i test | | |
| **Rust extra:** Avvia debug (Ctrl+F5) | | |
| **Rust extra:** Continua debug | | |
| **Rust extra:** Stop debug (Shift+F5) | | |
| **Rust extra:** Passo (step over) (F10) | | |
| **Rust extra:** Entra (step into) | | |
| **Rust extra:** Esci dalla funzione (step out) | | |
| **Rust extra:** Attiva/disattiva breakpoint (Ctrl+F9) | | |
| **Rust extra:** Breakpoint condizionale… | | |
| **Rust extra:** Logpoint… | | |
| **Rust extra:** Rimuovi tutti i breakpoint | | |
| **Rust extra:** Gerarchia chiamate (LSP) | | |
| **Rust extra:** Vai alla definizione del tipo (LSP) | | |
| **Rust extra:** Vai all'implementazione (LSP) | | |

### Plugins

| Entry | Shortcut | Notes |
|---|---|---|
| Plugin Manager... | `` |  |
| Markdown → HTML | `` | Built-in Rich text conversion (selection/document) |

### Windows

| Entry | Shortcut | Notes |
|---|---|---|

### LaTeX

| Entry | Shortcut | Notes |
|---|---|---|
| \documentclass | `` |  |
| \usepackage{} | `` |  |
| AMS Packages | `` |  |
| \begin{document} | `` |  |
| \title{} | `` |  |
| \author{} | `` |  |
| \date{} | `` |  |
| \maketitle | `` |  |
| \tableofcontents | `` |  |
| Insert Image… | `` |  |
| Tabella rapida… | `` |  |
| Wrap selection | `` |  |
| Wrap selection > itemize | `` |  |
| Wrap selection > enumerate | `` |  |
| Wrap selection > center | `` |  |
| Wrap selection > quote | `` |  |
| Wrap selection > equation | `` |  |
| Wrap selection > align | `` |  |
| Wrap selection > figure | `` |  |
| Wrap selection > table | `` |  |
| Wrap selection > verbatim | `` |  |
| Toggle math delimiters | `` |  |
| Sectioning | `` |  |
| Sectioning > \part{} | `` |  |
| Sectioning > \chapter{} | `` |  |
| Sectioning > \section{} | `` |  |
| Sectioning > \subsection{} | `` |  |
| Sectioning > \subsubsection{} | `` |  |
| Sectioning > \paragraph{} | `` |  |
| Sectioning > \subparagraph{} | `` |  |
| Sectioning > \part*{} | `` |  |
| Sectioning > \chapter*{} | `` |  |
| Sectioning > \section*{} | `` |  |
| Sectioning > \subsection*{} | `` |  |
| Sectioning > \subsubsection*{} | `` |  |
| Sectioning > Promote section | `` |  |
| Sectioning > Demote section | `` |  |
| Environments | `` |  |
| Environments > \begin{abstract} | `` |  |
| Environments > \begin{center} | `` |  |
| Environments > \begin{flushleft} | `` |  |
| Environments > \begin{flushright} | `` |  |
| Environments > \begin{verbatim} | `` |  |
| Environments > \begin{verbatim*} | `` |  |
| Environments > \begin{quote} | `` |  |
| Environments > \begin{quotation} | `` |  |
| Environments > \begin{verse} | `` |  |
| Environments > \begin{minipage} | `` |  |
| Environments > \begin{figure} | `` |  |
| Environments > \begin{equation} | `` |  |
| Environments > \begin{align} | `` |  |
| Environments > \begin{align*} | `` |  |
| List Environments | `` |  |
| List Environments > \begin{itemize} | `` |  |
| List Environments > \begin{enumerate} | `` |  |
| List Environments > \begin{description} | `` |  |
| List Environments > \item | `` |  |
| List Environments > \item[] | `` |  |
| Boxes | `` |  |
| Boxes > \mbox{} | `` |  |
| Boxes > \fbox{} | `` |  |
| Boxes > \makebox[]{} | `` |  |
| Boxes > \framebox[]{} | `` |  |
| Boxes > \parbox{}{} | `` |  |
| Boxes > \raisebox{}{} | `` |  |
| Boxes > \rule{}{} | `` |  |
| Character Styles | `` |  |
| Character Styles > \textbf{} | `` |  |
| Character Styles > \textit{} | `` |  |
| Character Styles > \texttt{} | `` |  |
| Character Styles > \textrm{} | `` |  |
| Character Styles > \textsf{} | `` |  |
| Character Styles > \textsc{} | `` |  |
| Character Styles > \textsl{} | `` |  |
| Character Styles > \emph{} | `` |  |
| Character Styles > \underline{} | `` |  |
| Character Styles > \textnormal{} | `` |  |
| Font Size | `` |  |
| Font Size > \tiny | `` |  |
| Font Size > \scriptsize | `` |  |
| Font Size > \footnotesize | `` |  |
| Font Size > \small | `` |  |
| Font Size > \normalsize | `` |  |
| Font Size > \large | `` |  |
| Font Size > \Large | `` |  |
| Font Size > \LARGE | `` |  |
| Font Size > \huge | `` |  |
| Font Size > \Huge | `` |  |
| Table Environments | `` |  |
| Table Environments > \begin{table} | `` |  |
| Table Environments > \begin{tabular} | `` |  |
| Table Environments > \begin{tabularx} | `` |  |
| Table Environments > \begin{longtable} | `` |  |
| Table Environments > \begin{xltabular} | `` |  |
| Table Environments > \begin{tblr} | `` |  |
| Table Environments > \begin{array} | `` |  |
| Horizontal Spacing | `` |  |
| Horizontal Spacing > \hspace{} | `` |  |
| Horizontal Spacing > \hspace*{} | `` |  |
| Horizontal Spacing > \hfill | `` |  |
| Horizontal Spacing > \hrulefill | `` |  |
| Horizontal Spacing > \dotfill | `` |  |
| Horizontal Spacing > \quad | `` |  |
| Horizontal Spacing > \qquad | `` |  |
| Horizontal Spacing > \enspace | `` |  |
| Horizontal Spacing > \,  (thin space) | `` |  |
| Horizontal Spacing > \:  (medium space) | `` |  |
| Horizontal Spacing > \;  (thick space) | `` |  |
| Horizontal Spacing > \ (forced space) | `` |  |
| Horizontal Spacing > \noindent | `` |  |
| Horizontal Spacing > \indent | `` |  |
| Vertical Spacing | `` |  |
| Vertical Spacing > \vspace{} | `` |  |
| Vertical Spacing > \vspace*{} | `` |  |
| Vertical Spacing > \vfill | `` |  |
| Vertical Spacing > \smallskip | `` |  |
| Vertical Spacing > \medskip | `` |  |
| Vertical Spacing > \bigskip | `` |  |
| Vertical Spacing > \\ (line break) | `` |  |
| Vertical Spacing > \\[] (line break with space) | `` |  |
| Vertical Spacing > \newline | `` |  |
| Vertical Spacing > \newpage | `` |  |
| Vertical Spacing > \clearpage | `` |  |
| Vertical Spacing > \cleardoublepage | `` |  |
| International Accents | `` |  |
| International Accents > \'{} — acute (á é) | `` |  |
| International Accents > \`{} — grave (à è) | `` |  |
| International Accents > \^{} — circumflex (â ê) | `` |  |
| International Accents > \"{}  — diaeresis (ä ë) | `` |  |
| International Accents > \~{} — tilde (ã ñ) | `` |  |
| International Accents > \={} — macron (ā ē) | `` |  |
| International Accents > \.{} — dot (ḃ ċ) | `` |  |
| International Accents > \u{} — breve (ă ĕ) | `` |  |
| International Accents > \v{} — caron (č š) | `` |  |
| International Accents > \c{} — cedilla (ç) | `` |  |
| International Accents > \H{} — double acute (ő) | `` |  |
| International Accents > \d{} — dot below (ạ) | `` |  |
| International Accents > \b{} — bar below (ḇ) | `` |  |
| Insert/Include File | `` |  |
| Insert/Include File > \input{} | `` |  |
| Insert/Include File > \include{} | `` |  |
| Insert/Include File > \includeonly{} | `` |  |
| Insert/Include File > Insert Image… | `` |  |
| Insert/Include File > \bibliography{} | `` |  |
| Insert/Include File > \bibliographystyle{} | `` |  |
| Review Comments (changes) | `` |  |
| Review Comments (changes) > \added{} | `` |  |
| Review Comments (changes) > \deleted{} | `` |  |
| Review Comments (changes) > \replaced{}{} | `` |  |
| Review Comments (changes) > \comment{} | `` |  |
| Review Comments (changes) > \usepackage[final]{changes} | `` |  |
| Cross References | `` |  |
| Cross References > \label{} | `` |  |
| Cross References > \ref{} | `` |  |
| Cross References > \pageref{} | `` |  |
| Cross References > \eqref{} | `` |  |
| Cross References > \cite{} | `` |  |
| Cross References > \cite[]{} | `` |  |
| Cross References > Choose citation… | `` |  |
| Cross References > \nocite{} | `` |  |
| Cross References > \footnote{} | `` |  |
| Cross References > \endnote{} | `` |  |
| Bibliography | `` |  |
| Bibliography > @article | `` |  |
| Bibliography > @book | `` |  |
| Bibliography > @inproceedings | `` |  |
| Bibliography > @incollection | `` |  |
| Bibliography > @misc | `` |  |
| Bibliography > @phdthesis | `` |  |
| Bibliography > @techreport | `` |  |
| Bibliography > @unpublished | `` |  |
| Bibliography > BibTeX Wizard... | `` |  |
| Bibliography > Import BibTeX file… | `` |  |
| Bibliography > Editor BibTeX… | `` |  |
| Bibliography > Format .bib file | `` |  |
| Bibliography > Sort by key | `` |  |
| Bibliography > Sort by year (descending) | `` |  |
| Bibliography > Check duplicate keys | `` |  |
| Insert Reference to Next Label | `Ctrl+Alt+R` |  |
| Insert Reference to Previous Label | `` |  |
| Edit Tables | `` |  |
| Edit Tables > Insert row above | `` |  |
| Edit Tables > Insert row below | `` |  |
| Edit Tables > Insert column left | `` |  |
| Edit Tables > Insert column right | `` |  |
| Edit Tables > Delete row | `` |  |
| Edit Tables > Delete column | `` |  |
| Add Magic Comments… | `` |  |
| Add Magic Comments… > % !TEX root = | `` |  |
| Add Magic Comments… > % !TEX program = pdflatex | `` |  |
| Add Magic Comments… > % !TEX program = lualatex | `` |  |
| Add Magic Comments… > % !TEX program = xelatex | `` |  |
| Add Magic Comments… > % !TEX program = tectonic | `` |  |
| Add Magic Comments… > % !TEX encoding = UTF-8 | `` |  |
| Add Magic Comments… > % !TEX spellcheck = it_IT | `` |  |
| Add Magic Comments… > % !TEX spellcheck = en_US | `` |  |
| Add Magic Comments… > % !BIB program = bibtex | `` |  |
| Add Magic Comments… > % !BIB program = biber | `` |  |
| Add Magic Comments… > % !arara: pdflatex | `` |  |
| Add Magic Comments… > % !arara: xelatex | `` |  |
| Add Magic Comments… > % !arara: lualatex | `` |  |
| Project tools | `` |  |
| Project tools > Tables/equations/environments wizard… | `` |  |
| Project tools > LaTeX symbol palette… | `` |  |
| Project tools > Project dashboard… | `` |  |
| Project tools > Build recipes… | `` |  |
| Project tools > Check toolchain… | `` |  |
| Project tools > Global references | `` |  |
| Project tools > ChkTeX / lacheck / latexindent / tex-fmt… | `` |  |
| Project tools > Automatic ChkTeX on save | `` | ✓ checkable |
| Project tools > Indices and glossaries | `` |  |
| Project tools > Indices and glossaries > \makeindex | `` |  |
| Project tools > Indices and glossaries > \makeglossaries | `` |  |
| Project tools > Indices and glossaries > \makenomenclature | `` |  |
| Project tools > Indices and glossaries > Run makeindex | `` |  |
| Project tools > Indices and glossaries > Run makeglossaries | `` |  |
| Project tools > Indices and glossaries > Run nomencl | `` |  |
| Project tools > ○ Python LaTeX fallback active | `` |  |
| **Rust extra:** Formula Preview (Math Preview) | | |
| **Rust extra:** BibTeX Editor… | | |
| **Rust extra:** LaTeX Reference Check… | | |
| **Rust extra:** Edit Table (dialog)… (in Edit Tables) | | |
| **Rust extra:** Quick Table… (Table Rapid) | | |

### Help

| Entry | Shortcut | Notes |
|---|---|---|
| Context Help | `F1` |  |
| Manual | `` |  |
| About OxiPad... | `` |  |
| Check for Updates... | `` |  |
| Support the Project (PayPal)... | `` |  |
| **Rust extra:** Open the Project on GitHub... | | |
| **Rust extra:** Keyboard Shortcuts | | |
| **Rust extra:** Command Palette… (Ctrl+Shift+P) | | |

### Markdown (conditional, Markdown documents)

| Entry | Syntax / result |
|---|---|
| Bold | Wraps the selection in `**…**` |
| Italic | Wraps the selection in `*…*` |
| Strikethrough | Wraps the selection in `~~…~~` |
| Inline Code | Wraps the selection in backticks |
| Headings | Submenu of heading levels |
| Heading 1 | `# ` |
| Heading 2 | `## ` |
| Heading 3 | `### ` |
| Heading 4 | `#### ` |
| Bulleted List | `- ` |
| Numbered List | `1. ` |
| Task List | `- [ ] ` |
| Blockquote | `> ` |
| Link | `[text](url)` |
| Image | `![alt](url)` |
| Code Block | Fenced code block |
| Table | Markdown table |
| Horizontal Rule | `---` |
| Markdown → HTML | Converts the selection/document and opens the HTML output dialog |
| Markdown → text | Converts the selection/document to plain text (replaces in editor) |
| Markdown → DOCX | Saves the document as a Word DOCX through the native Rust converter (no pandoc; local images embedded) |
| Markdown → LaTeX | Saves the document as a LaTeX fragment through the native Rust converter (no pandoc; `graphicx`, `[normalem]{ulem}` and `hyperref` packages for images, strikethrough and links) |

### Window

- **Rust extra:** Previous Document (MRU) (Ctrl+Tab, requires >1 tab)
- **Rust extra:** One radio per open tab (Alt+1…Alt+9 for the first nine; • marks modified tabs)

LaTeX snippet submenus (Sections, Environments, List Environments, Boxes, Character Styles, Font Size, Table Environments, Horizontal/Vertical Spacing, International Accents, Insert/Include File, Review Comments (changes), Cross References, Bibliography, Edit Tables, Add Magic Comments…, Project Tools incl. Indexes and Glossaries) list every command above; the entries insert the named snippet at the caret (wrapping the selection where applicable), promote/demote sections, or open the named dialog. With **Compact LaTeX Menu** on (Preferences → Language), the snippet submenus (Boxes, Character Styles, Font Size, Spacing, Accents, Review Comments, Magic Comments — 84 entries) leave the menu bar but stay in the command palette.

---

## 28. Complete Settings Key Reference (Appendix B)

All keys of schema 1 (`crates/oxi-config/src/schema.rs`, TOML file, `schema = 1`), grouped by section as written to disk (`[section]` + `name = value`; logical key shown as `section/name`). Defaults are the schema defaults. Keys marked *(secrets)* are stored only in the secrets file, never in the main settings file. Internal/ephemeral keys (window geometry, panel order, usage counters, caches) are listed for completeness.

### `editor` (29 keys)

| Key | Default |
|---|---|
| `editor/font_family` | — (none) |
| `editor/font_size` | 11 |
| `editor/tab_width` | 4 |
| `editor/use_tabs` | false |
| `editor/auto_indent` | true |
| `editor/auto_indent_paste` | false |
| `editor/auto_close` | true |
| `editor/show_line_numbers` | true |
| `editor/show_fold_margin` | true |
| `editor/show_whitespace` | false |
| `editor/show_eol` | false |
| `editor/word_wrap` | false |
| `editor/fast_typing` | true |
| `editor/show_minimap` | false |
| `editor/breadcrumbs` | false |
| `editor/sticky_scroll` | false |
| `editor/minimap_hover_preview` | false |
| `editor/typewriter_mode` | false |
| `editor/git_gutter` | true |
| `editor/git_blame_inline` | false |
| `editor/vim_mode_enabled` | false |
| `editor/edge_column` | 0 |
| `editor/typewriter_deadzone` | 0 |
| `editor/smart_typography` | false |
| `editor/paragraph_focus` | false |
| `editor/follow_file` | false |
| `editor/smart_highlight_enabled` | true |
| `editor/inline_math_preview` | true |
| `editor/shortcut_overrides` | "{}" |
| `editor/shortcut_profile` | "oxipad" |

### `theme` (3 keys)

| Key | Default |
|---|---|
| `theme/active` | "Dark" |
| `theme/follow_system` | false |
| `theme/min_contrast` | false |

### `file` (32 keys)

| Key | Default |
|---|---|
| `file/default_encoding` | "UTF-8" |
| `file/default_line_ending` | "LF" |
| `file/backup_on_save` | false |
| `file/autobackup_enabled` | false |
| `file/autosave_to_backup` | false |
| `file/crash_recovery` | true |
| `file/autobackup_interval` | 5 |
| `file/autobackup_dir` | "" |
| `file/autobackup_max_per_file` | 20 |
| `file/autobackup_max_total` | 200 |
| `file/trim_trailing` | false |
| `file/add_newline_eof` | true |
| `file/autosave_on_focus_loss` | false |
| `file/autoreload_on_change` | false |
| `file/restore_session` | true |
| `file/restore_unsaved` | true |
| `file/defer_session_tabs` | true |
| `file/defer_tabs_threshold_mb` | 4 |
| `file/prefetch_budget_mb` | 256 |
| `file/recent_max` | 20 |
| `file/recent_paths` | (see section) |
| `file/pinned_paths` | (see section) |
| `file/page_paper` | "A4" |
| `file/page_orientation` | "portrait" |
| `file/page_margin_top` | 20 |
| `file/page_margin_bottom` | 20 |
| `file/page_margin_left` | 25 |
| `file/page_margin_right` | 25 |
| `file/page_margins_mm` | "" |
| `file/page_unit` | "mm" |
| `file/pages_per_sheet` | 1 |
| `file/page_order` | "lrtb" |

### `build` (19 keys)

| Key | Default |
|---|---|
| `build/auto_rerun` | true |
| `build/save_before` | true |
| `build/panel_always` | true |
| `build/terminal_cmd` | "" |
| `build/keep_synctex` | true |
| `build/clean_aux_before_compile` | false |
| `build/clean_aux_after_compile` | false |
| `build/draft_mode` | false |
| `build/trigger_on_save` | false |
| `build/trigger_on_edit` | false |
| `build/trigger_on_file_change` | false |
| `build/trigger_on_edit_delay_ms` | 900 |
| `build/latex_auxiliary_auto` | true |
| `build/respect_magic_program` | true |
| `build/latex_auto_clean_retry` | true |
| `build/output_max_lines` | 10000 |
| `build/timeout_seconds` | 300 |
| `build/engine` | "latexmk" |
| `build/unified_errors` | true |

### `preview` (15 keys)

| Key | Default |
|---|---|
| `preview/sync_reverse` | true |
| `preview/enabled` | false |
| `preview/delay_ms` | 500 |
| `preview/sync_cursor` | true |
| `preview/sync_highlight` | false |
| `preview/external_viewer_command` | "" |
| `preview/mermaid` | false |
| `preview/continuous` | true |
| `preview/renderer` | "hayro" |
| `preview/crop_enabled` | false |
| `preview/crop_top` | 0 |
| `preview/crop_bottom` | 0 |
| `preview/crop_left` | 0 |
| `preview/crop_right` | 0 |
| `preview/links_highlight` | true |

### `view` (18 keys)

| Key | Default |
|---|---|
| `view/tiling_edge_percent` | 25 |
| `view/ui_scale` | 100 |
| `view/toolbar` | true |
| `view/lang_toolbar` | false |
| `view/quick_search` | false |
| `view/statusbar` | true |
| `view/window_title_full_path` | true |
| `view/focus_mode` | false |
| `view/split_sync_zoom` | false |
| `view/tiling_enabled` | true |
| `view/tiling_edge_ratio` | (see section) |
| `view/tiling_file_browser_only` | false |
| `view/left_panels` | (see section) |
| `view/left_side` | "left" |
| `view/dock_order` | "" |
| `view/preview_position` | "right" |
| `view/latex_layout_on_open` | false |
| `view/latex_menu_compact` | false |
| `view/preview_height` | 280 |

### `file_browser` (1 keys)

| Key | Default |
|---|---|
| `file_browser/follow_active_file` | true |

### `search` (1 keys)

| Key | Default |
|---|---|
| `search/auto_refresh_results` | true |

### `find` (3 keys)

| Key | Default |
|---|---|
| `find/floating` | false |
| `find/transparent_enabled` | false |
| `find/opacity` | 70 |

### `autocomplete` (6 keys)

| Key | Default |
|---|---|
| `autocomplete/enabled` | true |
| `autocomplete/threshold` | 2 |
| `autocomplete/cross_tab` | false |
| `autocomplete/snippets` | true |
| `autocomplete/api_dict` | true |
| `autocomplete/lsp` | true (activates when the server is installed if not explicitly chosen) |

### `lsp` (5 keys)

| Key | Default |
|---|---|
| `lsp/commands` | "" |
| `lsp/diagnostics_on_save` | true |
| `lsp/semantic_tokens` | true |
| `lsp/inlay_hints` | true |
| `lsp/format_on_save` | false |

### `rest` (3 keys)

| Key | Default |
|---|---|
| `rest/max_response_bytes` | 50 * 1024 * 1024 |
| `rest/data` | "" |
| `rest/secrets` | "" |

### `window` (3 keys)

| Key | Default |
|---|---|
| `window/geometry` | — (bytes, hex in TOML) |
| `window/state` | — (bytes, hex in TOML) |
| `window/fullscreen` | false |

### `toolbar` (1 keys)

| Key | Default |
|---|---|
| `toolbar/items` | (see section) |

### `spellcheck` (3 keys)

| Key | Default |
|---|---|
| `spellcheck/enabled` | false |
| `spellcheck/user_words` | "" |
| `spellcheck/language` | "it" |

### `ai` (17 keys)

| Key | Default |
|---|---|
| `ai/api_key` | "" |
| `ai/endpoint` | "" |
| `ai/provider` | "" |
| `ai/assistant_model` | "" |
| `ai/system_prompt` | "" |
| `ai/max_tokens` | "" |
| `ai/acp_command` | "" |
| `ai/insecure_tls` | false |
| `ai/git_allowed` | (list) |
| `ai/audit_log` | (list) |
| `ai/anthropic_key` | "" |
| `ai/openai_key` | "" |
| `ai/gemini_key` | "" |
| `ai/deepseek_key` | "" |
| `ai/ollama_key` | "" |
| `ai/llamacpp_key` | "" |
| `ai/model` | "" |

### `git` (2 keys)

| Key | Default |
|---|---|
| `git/github_token` | "" |
| `git/gitlab_token` | "" |

### `plugin` (3 keys)

| Key | Default |
|---|---|
| `plugin/clipboard_history_key` | "" |
| `plugin/disabled` | (see section) |
| `plugin/database_path` | "" |

### `websearch` (2 keys)

| Key | Default |
|---|---|
| `websearch/enabled_engines` | (see section) |
| `websearch/custom_engines` | "[]" |

### `ftp` (2 keys)

| Key | Default |
|---|---|
| `ftp/profiles` | "[]" |
| `ftp/passwords` | "" |

### `spreadsheet` (1 keys)

| Key | Default |
|---|---|
| `spreadsheet/csv_open` | "ask" |

### `db` (3 keys)

| Key | Default |
|---|---|
| `db/connections` | "[]" |
| `db/passwords` | "" |
| `db/query_history` | "[]" |

### `pq` (1 keys)

| Key | Default |
|---|---|
| `pq/state` | "" |

### `project` (1 keys)

| Key | Default |
|---|---|
| `project/files` | "" |

### `languagetool` (6 keys)

| Key | Default |
|---|---|
| `languagetool/enabled` | false |
| `languagetool/endpoint` | "http://127.0.0.1:8081/v2/check" |
| `languagetool/command` | "languagetool" |
| `languagetool/auto_start` | true |
| `languagetool/language` | "it" |
| `languagetool/max_chars` | 100_000 |

### `latex` (4 keys)

| Key | Default |
|---|---|
| `latex/env_usage_counts` | "{}" |
| `latex/cwl_directories` | (see section) |
| `latex/completion_usage_counts` | "{}" |
| `latex/chktex_background` | false |

### `function_list` (5 keys)

| Key | Default |
|---|---|
| `function_list/latex_hidden_kinds` | "" |
| `function_list/disabled_presets` | "" |
| `function_list/latex_prefer_project_parser` | true |
| `function_list/hidden_kinds` | "{}" |
| `function_list/hidden_kinds_by_lang` | "{}" |

### `include_list` (1 keys)

| Key | Default |
|---|---|
| `include_list/ref_folders` | "{}" |

Plus keys not in the Preferences tabs but set elsewhere: `file/recent_paths`, `file/pinned_paths` (Recent Files), `toolbar/items` (Customize Toolbar), `view/left_panels`/`left_side`/`dock_order`/`preview_height` (panel layout, session), `window/geometry`/`window/state`/`window/fullscreen` (window state), `latex/env_usage_counts`/`completion_usage_counts` (completion ranking), `function_list/hidden_kinds*` and `include_list/ref_folders` (Function List tab), plugin state under `plugin/disabled`, `plugin/catalog_url` (default `https://raw.githubusercontent.com/buzzqw/OxiPad/master/catalog/index.json`), `spreadsheet/csv_open` (`ask`/`sheet`/`text`), `db/connections` + `db/passwords` *(secrets)* + `db/query_history`, `rest/data` + `rest/secrets` *(secrets)* + `rest/max_response_bytes`, `pq/state` (Advanced Search), `websearch/enabled_engines` + `websearch/custom_engines`, `ftp/profiles` + `ftp/passwords` *(secrets)*, `git/github_token`/`git/gitlab_token` *(secrets)*, `ai/*` provider keys *(secrets)* and `plugin/clipboard_history_key` *(secrets)*, `project/files`, `spellcheck/*`, `languagetool/*` (endpoint default `http://127.0.0.1:8081/v2/check`, command `languagetool`, max chars 100000).

---

## 29. Themes, Languages, Accessibility

### Themes
17 built-in themes (Dark is the default): Dark, Light, Monokai, Nord, Dracula, Solarized Dark, One Dark, Matrix, Catppuccin Mocha, Gruvbox Dark, SynthWave '84, Solarized Light, Tokyo Night, GitHub Light, Ayu Dark, Plain Dark, Plain Light. Manage them in **Preferences → Appearance**: choose (applies immediately), import/export JSON, edit colours live (editor background/foreground, margin, caret line, selection + per-token colours). User themes persist in `themes_custom.json` and replace a built-in of the same name. **Follow system theme** (`theme/follow_system`) and **Dark Theme** (View menu) switch light/dark with the OS/selection. **Minimum WCAG AA contrast** (`theme/min_contrast`) raises any theme's editor palette and syntax tokens to ≥ 4.5:1 (all built-ins pass, test-pinned).

### Interface languages (i18n)
Nine UI languages: Italian (default/fallback source), English, German, Spanish, French, Polish, Russian, Chinese, Hindi (`i18n/language`; unset = system/first-run detection). Menus, tooltips, dialogs and panels are translated in all nine; all language tables are kept complete (every key present and non-empty), and interpolated fragments are translated too. The ru/zh/hi tables are machine-translated and await native-speaker review. Change it in **Preferences → Language** (applied immediately, no restart). Dictionary/spellcheck language is independent (Document menu). i18n tables live in `assets/i18n/` (`ui.<lang>.yaml`).

### Accessibility
`Alt+letter` opens menus (existing Alt shortcuts win), letters jump to items in an open menu, and Enter is the default button only in non-destructive dialogs. Interface text meets WCAG AA (≥ 4.5:1) with every theme; the minimum-contrast option above covers editor text. Interface zoom 80–200 % (`view/ui_scale`) applies live. **Screen readers are blocked** on iced 0.14 not yet exposing AccessKit plumbing — see [Known limitations](#30-known-limitations). IME input is implemented via a delegating wrapper (preedit passthrough to the winit overlay); the manual IBus/Fcitx5 matrix still has to run, and Wayland needs a separate feature decision.

---

## 30. Known Limitations

Highlights:

- **No TeX Live/pandoc/hunspell on the dev machine:** entries needing them are skipped in the menu collaudo (626 run, 20 skipped on the Intel N97; a 642/642 zero-skip run exists from the retired test PC). SyncTeX with Tectonic was verified on a machine with Tectonic 0.17 (live round-trip test), never on the N97. The Rust fallbacks are used and tested when the tools are missing.
- **Windows/macOS:** Windows compiles (`cargo check --target x86_64-pc-windows-gnu`) but a full Windows build/run is not yet verified; macOS is untouched. GitHub Actions is enabled (`windows` active, `tests` disabled manually).
- **Catalog:** no signed catalog is published in `catalog/` yet (only an unsigned, empty placeholder `index.json`); the default URL is reachable because the repository is public, but catalog installs still require a signed index and a build with the official signing key.
- **Huge files (≥ 64 MB, piece mode):** no syntax colours, folding or local completion; a match longer than 64 KB across two search windows can be missed; no save-format/local-history snapshot; non-UTF-8/BOM huge files, Replace All and a few rare commands (Vim registers, sorting) still build one full copy; crash recovery keeps only the edits made to the file (up to 64 MB of new text) and reapplies them if the file on disk has not changed since. Unsaved documents over 64 MB that have never been saved to a file are not covered.
- **Unicode grid:** a character as perceived (emoji sequences, letters with combining accents, Indic syllables) is one step for the caret, the selection, Backspace and Delete, and takes one or two cells as in a terminal. Fallback fonts are drawn cell by cell, so Indic scripts look slightly spaced. Right-to-left text is displayed but the caret still moves in logical order.
- **Panels:** floating (in-window) and detached (OS window) panels are implemented (section 11). Markdown books over 600 lines are handled in rendered parts.
- **LSP client:** diagnostics can be requested on demand and refresh automatically on save when Autocomplete → LSP is enabled; hover is automatic as a tooltip on code files and available as a menu action; semantic highlighting is applied from server semantic tokens; inlay hints are shown as end-of-line annotations; call hierarchy and workspace file create/rename/delete edits are supported (deleted or overwritten files go to the trash; the project root and files with unsaved changes are refused); type definition/implementation are used as fallback for Go to Definition and server commands from code actions are executed; see section 20.
- **Debugger:** requires an external DAP adapter (`debugpy`, `dlv`, `lldb-dap`/`lldb-vscode`, or `OXIPAD_DAP_COMMAND`/`.oxipad/debug.json`); breakpoints persist per project in `.oxipad/breakpoints.json`, while watch expressions are kept for the current session; no disassembly/register view or exception-filter UI yet.
- **PDF viewer:** `/PageLabels` still missing.
- **Git panel:** no SVN (out of scope) by design.
- **Update check:** queries GitHub's public `releases/latest` endpoint for this repository and maps 404 to a dedicated “no release available” message.
- **Updating (Help › Check for Updates):** only a release newer than the running version is offered (never a downgrade), with its size and release notes. The updater only considers release assets for the running operating system and architecture (a Windows `.exe` is never chosen on Linux or macOS). Before downloading OxiPad checks that the folder of the executable is writable (a system-wide install must be updated with its package manager). The download must match the release's published SHA-256 and carry a valid Ed25519 signature verified against the public key embedded in the running binary (unsigned or tampered releases are refused), and the new binary must start and report the expected version (`--version`) before it replaces the installed one; otherwise the installed version is left untouched. No backup copy is kept next to the executable. Afterwards **Restart now** saves the session (unsaved documents included) and starts the new version; **Later** keeps working with the current one and the new version starts next time.

---

## 31. User-defined Languages, Hex Editor, Crash Recovery

### User-defined languages
TOML files in `<config>/languages/` (`name`, `extensions`, line/block comment, keywords, types, builtins, string delimiters, operators, case option) become rule tables for the same engine as the shipped lexers; they win over a shipped language with the same extension and appear in **Document → Set File Type**. **Define User Language…** writes a commented template and opens it; saving any file in that folder reloads the languages and recolours open documents; invalid files are reported by name and reason. This is **not** a full Notepad++ UDL (no folding keywords, no nested delimiters).

### Hex editor
The Hex Viewer dock (Plugins → Hex Viewer, `Ctrl+Alt+H`; left tab 8) edits files on disk: click a byte to place the cursor, overwrite/insert/delete, Replace All on byte sequences, undo/redo, changed bytes in red. **Byte/riga** selects 8/16/24/32/48/64 bytes per row directly in the toolbar. Under the hex rows an **encoding preview** decodes the bytes at the cursor in UTF-8, UTF-16 LE/BE, Windows-1252, Shift-JIS and GBK. A byte piece table keeps the original on disk — only visible rows are read, at any file size. Saving streams to a temp file in the same folder, syncs, keeps permissions and renames over the original; a text tab of the same file is reloaded, and saving is refused while that tab has unsaved edits. Unsaved documents stay read-only in the dock.

### Crash recovery
See [section 14](#14-sessions-and-restore): 30-second atomic snapshots to `<data>/recovery.json`, restore/discard dialog on the next start. For documents over 64 MB the snapshot holds only the edits; if the file changed in the meantime they are not applied and stay in `recovery.prev.json`.

---

## 32. A Hidden Break

The status bar shows where the cursor is. Hold **Ctrl+Shift** and click that **line/column** field: a small arcade covers the window. A plain click does nothing.

The text underneath is not touched. **Esc** first cancels or pauses, and pressed again goes back to the editor with everything as it was. A game left halfway stays paused in memory until OxiPad closes: the same click brings it back.

- **Castle Defence** — tower defence on generated maps (meadow, desert, frozen land, volcano). Choose one of three maps, a path length (short, medium or long) and a difficulty, build beside the path, survive 30 waves, then continue endlessly if you wish. Use the **Length** buttons to regenerate the three maps with shorter or much longer winding paths.
  **Options** (button on setup) has three pages: *Game* (starting gold %, lives, wave-end bonus %, early-wave bonus %, gold per kill %, **gold interest %**, waves to win, map theme), *Enemies* (health %, health growth per wave %, speed %, extra speed per wave %), and *Towers* (unlock all paths 5/5, advanced manual tower tuning with cost/damage/range/fire-rate % for each tower and an explicit warning that manual tuning can break the game and records; **Restore defaults** resets everything). Games with unlock-all or manual tuning are sandbox and do not update records.
  Eight towers: ballista, cannon, frost crystal, storm tower, arcane obelisk, dragon brazier, **banner** (aura that boosts nearby towers' damage or reload speed) and **alchemist** (poison vials that ignore armour). Inspired by Bloons TD 6, towers have **2–5 upgrade paths** (banner 2; cannon, frost, alchemist 3; ballista, storm, dragon 4; arcane obelisk 5) with **5 ranks each**. Upgrades from different paths combine on the same tower, but normally only one path can pass rank **2/5** and reach **5/5**; the others stop at 2/5. With **Unlock all paths (5/5)** every path can reach 5/5. Paths include rapid fire, piercing, long ballista, volley, bombardment, incendiary, flak (also hits flyers), blizzard, ice prison, ice blade, chain, heavy bolt, overload, static discharge, obelisk, nova, arcane flow, resonance, collapse, long flame, inferno, blue flame, lava tongue, bulwark, haste, toxin, poison cloud and acid. Hover upgrade buttons for descriptions. Cannons cannot hit flyers unless upgraded with flak, frost slows, arcane beams ignore armour.
  **24 enemies**, including 5 bosses with phases: warlord, wyrm, flying dreadnought, necrocolossus and leviathan, plus hound, herald, necromancer, stone golem, harpy, berserker, crystal cluster, shard, wraith and existing types. Combinable BTD6-style **traits** appear on later waves: **Camo** (only towers with detection can target it), **Fortified**, **Regrowing**, **Shielded**, **Splitting** and **Enraged**; pips above health bars show active traits. Enemies reusing another monster's sprite use a distinct tinted colour. Arcane, banner aura and alchemist detect Camo by default; ballista (long ballista 3/5), cannon (flak 2/5), frost (ice blade 3/5), storm (static discharge 2/5) and dragon (long flame 2/5) unlock it. The **Bestiary** button on setup browses all 24 enemies with stats, descriptions, trait legend and Camo notes. The **AUTO** button on the map (or key `A`) auto-starts waves and is separate from Options. Poison/burn bypass shields. The bottom-right box previews the next wave with trait pips, and setup shows best score, wave and wins per difficulty.
  **Active tower abilities**: each tower has a manual ability on cooldown (bolt barrage, bombardment, ice prison, tempest, arcane nova, fiery breath, battle order, toxic miasma), triggered from the tower panel or with `Q`; a badge on the tower shows readiness/cooldown. **Boss bar** at the top shows name, health, shield, phase markers and announces phase changes.
  **Campaign**: 18 fixed missions across all themes with difficulties, wave counts and special rules (no spells, only 3 tower types), 1–3 stars per mission (3 with no lives lost), medals and progressive unlocking. **Relics** are offered every 5 waves: choose 1 of 3 permanent upgrades (damage, fire rate, range, gold, ability cooldown, interest, lives). **Damage types** (physical, fire, frost, bolt, arcane, poison) have enemy resistances/weaknesses shown in the Bestiary.
  Maps often have a **fork**: a second entrance joins the main path and enemies choose either route. **Theme hazards**: meadow gives +10% gold, desert enemies are faster with sandstorms reducing range, snow slows enemies and periodic blizzards slow them further, volcano boosts tower damage and geysers erupt damaging enemies. Nearby tower **synergies** boost damage (dragon+frost, storm+alchemist, cannon+frost, same-type formations). Gold interest, selling during a wave at reduced refund, **Daily Challenge** (fixed map/enemies with local daily record), **Boss Rush** (10 waves, a boss every wave) and **Heroic** mode (+25% tower cost, +15% enemy speed) are available from setup, alongside Arcade. Quality-of-life: clicking the bottom-right next-wave box opens the full wave preview (`B`), `F` cycles speed 0.5×/1×/2×/3×, per-tower damage/kills/slow statistics, 6 local achievements, and a **Resume game** button backed by automatic save of the ongoing game.
  Keys: `1`–`8` towers, `Space` call the wave, `A` toggle auto-start waves, `F` speed, `P` pause, `M` meteor, `G` frost, `Q` tower ability, `T` cycle aim, `U` buy the first available upgrade path, `V` sell, `B` full wave preview; click path buttons in the tower panel to choose a specific upgrade, relics with `1`–`3`, and right click cancels.
- **The Snake** — arrows or `WASD`, `Space` pauses. Golden apples are worth more, mushrooms shorten, gems let you pass through yourself and the rocks, grapes double the points.
- **The Gem Well** — falling blocks: before starting choose a **starting level from 1 to 10**; higher levels drop faster and score more, and the level still rises every 10 lines. The setup screen shows the best score with the starting level that achieved it, and **New game** returns to that setup screen so the starting level can be chosen again (the previous level is preselected). Arrows move and rotate, `Z` rotates back, `Space` drops, `C` holds a piece.
- **2048** — arrows or `WASD`, `U` undoes up to five moves.

Best scores, campaign stars, daily record and achievements are kept in `<data>/arcade.json`; the ongoing game is autosaved to `<data>/tower_save.json`. Delete the files to start over.

---

*Manual updated: OxiPad 1.0*

