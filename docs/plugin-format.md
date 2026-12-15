# OxiPad plugins: how they work and how to write one

> Status: ABI 1 + ABI 2. Worked example:
> [`../samples/hello-plugin/`](../samples/hello-plugin/README.md).

There are two kinds of plugin, with the same command surface:

| Kind | Where it lives | Signature | Best for |
|---|---|---|---|
| **Built-in** | Rust code in `crates/oxi-plugin/src/builtin.rs`, compiled into the app | none (in-process trust) | features shipped with OxiPad; full access to workspace crates |
| **External** | a signed directory (`plugin.toml` + `plugin.wasm` + `plugin.sig`) installed by the user | Ed25519, verified before instantiation | third-party extensions; sandboxed (fuel, memory cap, no ambient authority) |

Both appear as entries in the **Plugins** panel and menu, receive the
selection (or the whole document) as JSON args, and answer either with a
`replacement` (applied to the selection/document) or an `output` (shown
in the Plugins panel). Some built-ins additionally have a full desktop
panel (AI chat, database, FTP browser, REST client, compare view, web
search, spreadsheet): the panel is the rich UI, the built-in is the
plugin-API surface over the same crates.

## Quickstart: a plugin in five steps

You don't need the whole document to ship your first plugin. The worked
example in [`samples/hello-plugin/`](../samples/hello-plugin/) is a complete,
dependency-free ABI 1 plugin; its README is the executable recipe:

1. **Copy the sample**, edit `plugin.toml` (`id`, `name`, `commands`).
2. **Implement your commands** in `src/lib.rs` (~90 lines, no crates needed):
   answer with `{"replacement": …}` or `{"output": …}`.
3. **Build**: `rustup target add wasm32-unknown-unknown`, then
   `cargo build --release --target wasm32-unknown-unknown`.
4. **Bundle and sign**: put `plugin.toml` + `plugin.wasm` in a folder, sign
   with `oxipad-plugin-sign generate` / `sign` (your own key).
5. **Install**: copy the folder into the plugins directory and run OxiPad with
   `OXIPAD_PLUGIN_PUBKEY=<your public key>` — your commands appear in the
   Plugins panel/menu.

Exact commands: [`samples/hello-plugin/README.md`](../samples/hello-plugin/README.md).
The [walkthrough](#walkthrough-build-your-first-plugin) below repeats them with
notes; the ABI 1–3 sections, security model and catalog signing are reference
for when you need filesystem/network/AI imports or distribution — most plugins
never go there.

## Anatomy of an external plugin

A plugin is a directory installed in `<data>/oxipad/plugins/<id>/`:

```text
plugin.toml    declarative manifest
plugin.wasm    WASM module (ABI 1 or 2)
plugin.sig     Ed25519 signature of manifest+wasm (hex or base64)
```

At call time the host sends one JSON request per command:

```json
{"command": "echo", "args": {"text": "…"}}
```

`args.text` is the selected text, or the whole document when the
selection is empty and the command takes a selection. Panel buttons
add their widget values under `args.params`:

```json
{"inputs": {"name": "Ada"}, "checks": {"enthusiastic": true}}
```

The response is JSON too:

```json
{"ok": true, "result": {"replacement": "…"}}
```

```json
{"ok": false, "error": "…"}
```

`replacement` replaces the selection (or the text the command was given);
any other result (`output`) is shown in the Plugins panel.
`{"ok": false, ...}` produces a readable UI error — always return errors
that way instead of trapping.

## Manifest

```toml
schema = 1
id = "example.hello"
name = "Hello"
version = "0.1.0"
api = 1
capabilities = []          # "fs", "net", "process"

[[commands]]
id = "hello"
title = "Say hello"
description = "Shows a greeting in the Plugins panel"
takes_selection = false
```

`schema`, `api`, `id`, `name` and `version` are required. Command ids
must be unique. `id` is the stable identity used for install paths,
settings and the catalog: pick it once, never reuse it for a different
plugin. Ids are restricted to `[A-Za-z0-9._-]`.

### Declarative panels

A manifest may describe a small panel the desktop renders for you
(`[[panels]]` with `[[panels.widgets]]`): `label` (static text),
`input` (text field, `id` + `placeholder`), `checkbox` (`id`,
`label`, `default`) and `button` (`command`, `label`). Button presses
invoke the command with the widget values in `args.params` (see the
hello example). Widgets are intentionally simple — for rich UIs
(lists, tables, streaming) use a built-in plugin and a desktop panel.

## Walkthrough: build your first plugin

Start from the worked example in `samples/hello-plugin/` — a
dependency-free Rust module that implements the whole ABI 1 in ~90
lines, plus a declarative panel. To make your own:

1. **Scaffold.** Copy `samples/hello-plugin/` and edit `plugin.toml`:
   change `id`, `name`, `version` and the `[[commands]]` list (keep
   `schema = 1` and `api = 1` unless you need ABI 2 imports).
2. **Implement commands** in `src/lib.rs`: dispatch on
   `args.command` in `handle()`, read `args.text` /
   `args.params.inputs|checks`, answer with `replacement` or
   `output`. Unknown commands must return an error object, never a
   silent success.
3. **Build the module** (one-time target install):
   ```bash
   rustup target add wasm32-unknown-unknown
   cargo build --release --target wasm32-unknown-unknown
   ```
4. **Assemble the bundle**: a directory with `plugin.toml`,
   `plugin.wasm` (the compiled module) and, after signing,
   `plugin.sig`.
5. **Sign it** with your own key (development):
   ```bash
   # generate an Ed25519 key pair (writes the PKCS#8 private key)
   cargo run -p oxi-plugin --bin oxipad-plugin-sign -- generate my.pk8

   # show the public key to embed/trust
   cargo run -p oxi-plugin --bin oxipad-plugin-sign -- pubkey my.pk8

   # sign manifest+wasm and write plugin.sig
   cargo run -p oxi-plugin --bin oxipad-plugin-sign -- sign my.pk8 ./my-bundle
   ```
6. **Install and trust your key for development**:
   ```bash
   mkdir -p ~/.local/share/oxipad/plugins/<your.id>
   cp my-bundle/* ~/.local/share/oxipad/plugins/<your.id>/
   OXIPAD_PLUGIN_PUBKEY=<pubkey-from-step-5> oxipad
   ```
   With `OXIPAD_HOME` set, the folder is `$OXIPAD_HOME/data/plugins`.
   Then open the **Plugins** panel (or the Plugins menu): your plugin
   should offer its commands.
7. **Verify in the test suite** (optional): `crates/oxi-plugin` has an
   env-gated test that loads a signed bundle through the real loader:
   ```bash
   OXIPAD_SAMPLE_PLUGIN_DIR=$PWD/my-bundle \
   OXIPAD_PLUGIN_PUBKEY=<pubkey> \
   cargo test -p oxi-plugin sample_plugin -- --nocapture
   ```

## ABI 1 (the module contract)

The module must export:

| Export | Signature | Meaning |
|---|---|---|
| `memory` | linear memory | data exchange |
| `oxipad_abi` | `() -> i32` | must return `1` |
| `oxipad_alloc` | `(i32) -> i32` | offset for the request |
| `oxipad_call` | `(i32, i32) -> i64` | `(ptr << 32) \| len` of the response |

Available host imports: `oxipad.log(ptr, len)` (appends a line to the
call logs) and `oxipad.has_capability(ptr, len) -> i32` (1 only for a
capability declared in the manifest).

There are **no** imports for network, filesystem or processes in
ABI 1: a module importing them is refused at instantiation. Capability
is a declaration, not an implicit permission.

## ABI 2 (host imports)

Manifests with `api = 2` may import additional host functions (same
`(ptr, len) -> i64` packed-pointer JSON protocol; the guest
`oxipad_abi()` must return the declared version, and ABI 1 modules
importing them still fail instantiation):

| Import | Capability | Request | Result |
|---|---|---|---|
| `oxipad.fs_read` | `fs` | `{"path"}` | `{"content": …}` (UTF-8 lossy, 1 MiB cap) |
| `oxipad.fs_write` | `fs` | `{"path","content"}` | `{"written": bytes}` (parent dirs created in sandbox) |
| `oxipad.http_get` | `net` + host `allow_network` | `{"url"}` | `{"status": N, "body": …}` (512 KiB cap) |
| `oxipad.spawn` | `process` | `{"program","args":[…]}` | `{"status": exit\|null, "stdout": …}` (bare program name via PATH, sandbox cwd, 30 s timeout kill) |

Filesystem access is confined to the host-configured
`HostLimits.sandbox_root` (absolute paths and `..` escapes are
rejected; the desktop sets it to the startup working directory).
Network is off unless the host sets `allow_network: true`
(desktop default: off). Without the declared capability each import
returns `{"ok":false,"error":…}` instead of trapping.

## ABI 3 (domain imports)

Manifests with `api = 3` additionally get these imports (same
packed-pointer JSON protocol; an ABI 2 module importing them still
fails instantiation):

| Import | Capability | Request | Result |
|---|---|---|---|
| `oxipad.http_post` | `net` + host `allow_network` | `{"url", "body"?, "headers"?: {name: value}}` | `{"status": N, "content_type"?, "body": …}` (512 KiB cap) |
| `oxipad.ai_chat` | `ai` + host AI template | `{"prompt"}` or `{"messages": [{"role","content"}…], "system"?, "model"?}` | `{"output": …}` (2 MiB cap) |
| `oxipad.ai_stream_begin` | `ai` + host AI template | `{"prompt"}` or `{"messages": [{"role","content"}…], "system"?, "model"?}` (same fields and caps as `ai_chat`) | `{"session": <id>}` |
| `oxipad.ai_stream_next` | `ai` + live session | `{"session": id}` | `{"text": "…", "think": "…", "done": bool}` (blocks up to 300 s for at least one provider event, then drains immediately available events) |
| `oxipad.ai_stream_cancel` | `ai` + live session | `{"session": id}` | `{"cancelled": true}` |

Streaming is chunked within a single guest invocation: all three
calls happen inside ONE `oxipad_call` — `ai_stream_begin`, then
`ai_stream_next` repeatedly, then optionally `ai_stream_cancel` —
and sessions do not survive across `oxipad_call` calls (at most 4
concurrent sessions; a fifth is refused). `ai_stream_next` returns
`done: true` when the provider stream has ended and the buffer is
drained, and the session is then removed; an unknown session id is
an error. Usage, speed and notes are not exposed to guests: the
guest accumulates `text` (and `think`) itself, the imports only move
chunks. `ai_chat` remains the one-shot path for a complete reply.

`ai_chat` returns the complete reply in one call. The guest
never sees credentials: provider, model, base URL and API key come
from a host-side template (`HostLimits::ai`, populated by the desktop
from the AI panel settings — `ai_panel::plugin_ai_template`); with no
template configured, or without the `ai` capability, the import is
refused with an error. Guest overrides are validated (message count
and sizes capped, unknown roles rejected; `system` messages fold
into the system prompt).

The AI imports use the shared `oxi-ai` crate (provider builders and
response parsers) that also backs the desktop AI panel and the `oxipad.ai`
builtin, so all three paths shape requests identically.

## Writing a built-in plugin

Built-ins are plain Rust in `crates/oxi-plugin/src/builtin.rs`. The
trait is deliberately tiny:

```rust
pub trait BuiltinPlugin: Send + Sync {
    fn manifest(&self) -> &Manifest;
    fn call(&self, command: &str, args: &Value) -> Result<Value, PluginError>;
}
```

A minimal built-in follows the same shape as the shipped ones
(`TextToolsPlugin` is the smallest):

1. `struct MyPlugin { manifest: Manifest }` with `Default` delegating
   to `new()`.
2. In `new()`, build the manifest with `Manifest::builtin(id, name,
   commands, capabilities)`; each command is a `PluginCommand`
   (`id`, `title`, `description`, `takes_selection`). Capabilities are
   declared, not assumed (`Capability::Process` for the formatter).
3. In `call()`, match on `command`, read `args["text"]` /
   `args["params"]`, and return `json!({"replacement": …})`,
   `json!({"output": …})`, or `Err(PluginError::Protocol("…"))` with a
   readable Italian/English message matching the surrounding code.
4. Register it: add `Box::new(MyPlugin::new())` to
   `BuiltinRegistry::new()` and re-export the type from
   `crates/oxi-plugin/src/lib.rs`.
5. Add a unit test next to the other built-in tests in `builtin.rs`
   (call the plugin directly with JSON args; no GUI needed), and a
   menu-audit entry is picked up automatically from the manifest.

Reach for workspace crates (`oxi-crypto`, `oxi-spreadsheet`,
`oxi-http`, …) instead of hand-rolling: that is exactly what the
shipped built-ins do. If a feature needs streaming, rich widgets or
long-lived state, it belongs in a desktop panel (see below) with the
built-in as its command surface — not in a bigger `call()`.

## Security model

- External signatures are verified **before** compilation; an altered
  WASM or a modified manifest invalidates the signature.
- Linear memory is capped at 64 MiB; every call has a fuel budget.
- ABI 1 has no network/process/filesystem access at all; ABI 2 gates
  each import behind a declared capability plus host limits
  (sandbox root, `allow_network` off by default on the desktop).
- The official public key is embedded with
  `OXIPAD_PLUGIN_PUBKEY=<hex>` at build time. For development the same
  variable can be set at runtime. A build without it refuses external
  installs and says so in the dialog.
- Built-ins run in-process with full trust: they are part of the app,
  reviewed and tested like the rest of the code.

## Signing and installation (external plugins)

```bash
# generate an Ed25519 key pair (writes the PKCS#8 private key)
cargo run -p oxi-plugin --bin oxipad-plugin-sign -- generate my.pk8

# show the public key to embed
cargo run -p oxi-plugin --bin oxipad-plugin-sign -- pubkey my.pk8

# sign manifest+wasm and write plugin.sig
cargo run -p oxi-plugin --bin oxipad-plugin-sign -- sign my.pk8 ./plugins/example.hello
```

Installation: copy the directory to
`$XDG_DATA_HOME/oxipad/plugins/` (`~/.local/share/oxipad/plugins`).
With `OXIPAD_HOME` set, the folder is `$OXIPAD_HOME/data/plugins`.

Keep the private key offline and out of the repository, always. A key
committed to git is a published key.

## Catalog (Plugin Manager › Catalogo)

The Plugin Manager can install, update and uninstall signed WASM
plugins from a catalog: a folder published as-is. The official catalog
lives **inside this repository** in the `catalog/` folder (maintainer
decision 2026-12-15; no separate plugins repository), with default URL
`https://raw.githubusercontent.com/buzzqw/OxiPad/master/catalog/index.json`
(setting `plugin/catalog_url`; `file://` URLs work for local catalogs).
The repository becomes public at the first real release, which is what
makes that raw URL reachable anonymously.

```text
catalog/
  index.json        # schema 1: id, name, version, description, files
  index.json.sig    # Ed25519 over "oxipad-catalog-v1\0" + index.json
  hello/plugin.toml
  hello/plugin.wasm
  hello/plugin.sig  # the plugin's own signature
```

```bash
# sign every plugin folder, then build and sign the index
oxipad-plugin-sign sign    my.pk8 catalog/hello
oxipad-plugin-sign catalog my.pk8 catalog
```

The index records size and SHA-256 of every file. Installing downloads
the three files into a hidden folder next to the plugins, checks size and
SHA-256, verifies the plugin signature, checks that id and version match
the index, and only then replaces `plugins/<id>/` with a rename: any
failure leaves the installed version untouched. The index signature uses
its own domain, so a plugin signature can never pass as a catalog
signature. Ids are restricted to `[A-Za-z0-9._-]` and file paths in the
index cannot leave the catalog folder.

Both checks use the same official public key: a build without
`OXIPAD_PLUGIN_PUBKEY` says so and installs nothing.

**Still to do by the maintainer** (not automatable from here): generate
the official key pair and keep the private key offline, build releases
with `OXIPAD_PLUGIN_PUBKEY`, and publish the first signed catalog in
the `catalog/` folder of this repository (which goes public at the
first real release).

## Troubleshooting

| Symptom | Likely cause |
|---|---|
| Plugin does not appear | Not in `<data>/oxipad/plugins/<id>/`, `plugin.sig` missing/invalid, or the build does not trust your key (`OXIPAD_PLUGIN_PUBKEY` unset/mismatched). Disabled plugins stay hidden from command dispatch. |
| “signature” / verification error | Manifest or wasm changed after signing. Re-sign the whole bundle directory. |
| Module refused at instantiation | Imports beyond ABI 1 (network/fs/process) in an `api = 1` module, or missing exports (`memory`, `oxipad_abi`, `oxipad_alloc`, `oxipad_call`). |
| Command returns an error object | Your `handle()` rejected it (unknown command, missing/empty `args.text`). Errors are data: check the Plugins panel output. |
| `fs_read`/`http_get`/`spawn` returns `ok:false` | Capability not declared in the manifest, sandbox path escape, or `allow_network` off on the host. |
| Catalog installs nothing | No `OXIPAD_PLUGIN_PUBKEY` in the build, or index signature mismatch. The dialog says which. |

## Built-in plugins

Pure Rust, same interface (`oxi_plugin::BuiltinPlugin`):

- **Text tools** (`oxipad.text`): sort lines, unique lines, trim,
  upper/lower case, Base64 encode/decode.
- **Encrypt** (`oxipad.encrypt`): encrypt/decrypt the selection
  with the AEAD envelopes (`oxi-crypto`).
- **Git** (`oxipad.git`): read-only status, branch, log and diff.
- **Hex viewer** (`oxipad.hex`): hex dump and decode.
- **Compare** (`oxipad.compare`): unified diff against the clipboard,
  files or panel input; opening it from the Plugins panel/menu
  normally lands in the compare view.
- **Formatter** (`oxipad.formatter`): rustfmt, black, ruff, prettier,
  gofmt, clang-format, shfmt, latexindent, plus native JSON/XML
  formatting and per-language configured commands.
- **REST client** (`oxipad.rest`): HTTP requests with the workspace
  REST engine (auth, bodies, curl conversion); the full panel is the
  rich UI.
- **Web search** (`oxipad.websearch`): Wikipedia and DuckDuckGo plus
  the configured engines from the web-search settings.
- **LanguageTool** (`oxipad.languagetool`): grammar check via HTTP.
- **Spreadsheet CSV** (`oxipad.spreadsheet`): table preview and
  TSV/CSV/Markdown/JSON conversion, formula evaluation. XLS/XLSX/ODS
  import reads saved values (not formulas) into an editable CSV buffer.
- **AI** (`oxipad.ai`): non-streaming chat through the provider
  configured in the desktop AI panel (Anthropic, OpenAI, Gemini,
  DeepSeek, Ollama, llama.cpp): the desktop injects provider, model,
  system prompt, max tokens and the per-provider secret
  (`ai/{provider}_key` in `secrets.toml`, 0600, never in
  `settings.toml`; local providers inject their server URL instead).
  Without an injected provider the legacy path still applies:
  endpoint/model from Preferences → AI settings (`ai/endpoint`,
  `ai/model`), single key `ai/api_key`, and the environment variables
  `OXIPAD_AI_KEY`, `OXIPAD_AI_MODEL`, `OXIPAD_AI_ENDPOINT` take
  precedence there.
- **Database** (`oxipad.db`): read-only SELECT/WITH/PRAGMA/EXPLAIN
  queries, table list and schema over SQLite, PostgreSQL and MySQL
  through the workspace `oxi-db` engine — the same code as the
  desktop database panel. The panel takes a saved connection name
  (fields and password injected by the desktop from the secret store;
  passwords never come from panel fields) or explicit
  kind/host/port/database/user fields plus a SQLite path.
  PostgreSQL TLS is selectable per connection (`sslmode`:
  `disable`/`prefer`/`require`, rustls with system roots; the
  desktop dialog exposes it and `?sslmode=` round-trips in
  connection URLs).
- **FTP** (`oxipad.ftp`): list, download, upload, mkdir, rename and
  remove over FTP, FTPS and SFTP through the workspace `oxi-remote`
  engine (TOFU `known_hosts` for SFTP; plaintext FTP only with
  explicit consent: a typed `ftp://` URL or a saved profile that
  allows it). A saved desktop profile can be named in the panel; its
  password comes from the secret store (`ftp/passwords`), never from
  panel fields. SMB is not a plugin protocol: in the desktop it is a
  system mount.
- **Rich text** (`oxipad.richtext`): Markdown → HTML or text.
- **Search** (`oxipad.search`): text search helpers for panels.

Additional plugins are added one at a time: the contract is this
format, not a Qt API. The sample in `samples/hello-plugin/` teaches
the minimal ABI and is verified by an env-gated test in `oxi-plugin`
(`OXIPAD_SAMPLE_PLUGIN_DIR` + `OXIPAD_PLUGIN_PUBKEY`).
