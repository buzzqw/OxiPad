# OxiPad plugin format

> Status: ABI 1 + ABI 2, 2026-12-11. Decision:
> [ADR-0012](adr/0012-plugin-abi-json-wasmi.md). Worked example:
> [`../samples/hello-plugin/`](../samples/hello-plugin/README.md).

A plugin is a directory installed in `<data>/oxipad/plugins/<id>/`:

```text
plugin.toml    declarative manifest
plugin.wasm    WASM module (ABI 1)
plugin.sig     Ed25519 signature of manifest+wasm (hex or base64)
```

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

`schema`, `api`, `id`, `name` and `version` are required. Command
ids must be unique.

## ABI 1

The module must export:

| Export | Signature | Meaning |
|---|---|---|
| `memory` | linear memory | data exchange |
| `oxipad_abi` | `() -> i32` | must return `1` |
| `oxipad_alloc` | `(i32) -> i32` | offset for the request |
| `oxipad_call` | `(i32, i32) -> i64` | `(ptr << 32) \| len` of the response |

Requests and responses are UTF-8 JSON:

```json
{"command": "hello", "args": {"text": "..."}}
```

```json
{"ok": true, "result": {"replacement": "..."}}
```

`{"ok": false, "error": "..."}` produces a readable UI error. If
the plugin does not use `replacement`, the result is shown in the
Plugins panel.

Available host imports:

- `oxipad.log(ptr, len)`: appends a line to the call logs;
- `oxipad.has_capability(ptr, len) -> i32`: 1 only for a capability
  declared in the manifest.

There are no imports for network, filesystem or processes. A module
importing them is not instantiated: capability is a declaration,
not an implicit permission.

## ABI 2 (host imports)

Manifests with `api = 2` may import additional host functions
(same `(ptr, len) -> i64` packed-pointer JSON protocol; the guest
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
(desktop default: off). Without the declared capability each
import returns `{"ok":false,"error":…}` instead of trapping.

## Security

- Signature verified before compilation; an altered WASM or a
  modified manifest invalidates the signature.
- Linear memory capped at 64 MiB; every call has a fuel budget.
- No network/process/filesystem access in ABI 1.
- The official public key is embedded with
  `OXIPAD_PLUGIN_PUBKEY=<hex>` at build time. For development the
  same variable can be set at runtime.

## Signing and installation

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

## Built-in plugins

Pure Rust, same interface (`oxi_plugin::BuiltinPlugin`):

- **Text tools** (`oxipad.text`): sort lines, unique lines, trim,
  upper/lower case, Base64 encode/decode.
- **Encrypt** (`oxipad.encrypt`): encrypt/decrypt the selection
  with the 2.3.0 AEAD envelopes (`oxi-crypto`).
- **Git** (`oxipad.git`): read-only status, branch, log and diff.
- **Hex viewer** (`oxipad.hex`): hex dump and decode.
- **Compare** (`oxipad.compare`): unified diff against the clipboard.
- **Formatter** (`oxipad.formatter`): rustfmt, black, prettier,
  plus native JSON/XML formatting.
- **REST client** (`oxipad.rest`): GET of the selected URL
  (explicit network only).
- **Web search** (`oxipad.websearch`): Wikipedia search.
- **LanguageTool** (`oxipad.languagetool`): grammar check via HTTP.
- **Spreadsheet CSV** (`oxipad.spreadsheet`): table preview and
  TSV/CSV conversion. XLS/XLSX/ODS import reads saved values (not
  formulas) into an editable CSV buffer.
- **AI** (`oxipad.ai`): OpenAI-compatible endpoint; endpoint/model
  in Preferences → AI settings (`ai/endpoint`, `ai/model`), API key
  in the dedicated secrets file (`secrets.toml`, 0600 permissions,
  never in `settings.toml`). Environment variables
  (`OXIPAD_AI_KEY`, `OXIPAD_AI_MODEL`, `OXIPAD_AI_ENDPOINT`) take
  precedence over both.
- **Database** (`oxipad.db`): pure-Rust SQLite (Limbo), read-only.
- **FTP** (`oxipad.ftp`): directory listing from `ftp://` URLs.
- **Rich text** (`oxipad.richtext`): Markdown → HTML or text.

Remaining 2.3.0 plugins are ported one at a time: the contract is
this format, not a Qt API. The sample in `samples/hello-plugin/`
teaches the minimal ABI and is verified by an env-gated test in
`oxi-plugin` (`OXIPAD_SAMPLE_PLUGIN_DIR` + `OXIPAD_PLUGIN_PUBKEY`).
