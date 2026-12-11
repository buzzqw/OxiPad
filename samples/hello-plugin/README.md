# Example OxiPad plugin ("Hello")

A minimal, dependency-free plugin for the OxiPad ABI 1
(see `docs/plugin-format.md`). It teaches the whole contract with
two commands:

| Command | Behaviour |
|---|---|
| `hello` | Returns `{"output": "Ciao da Hello!"}` — shown in the Plugins panel. |
| `echo` (selection) | Returns `{"replacement": "<the selection>"}` — replaces the selection with itself (round-trip check). |

## How it works

The WebAssembly module exports exactly four symbols:

| Export | Signature | Meaning |
|---|---|---|
| `memory` | linear memory | request/response exchange buffer |
| `oxipad_abi` | `() -> i32` | must return `1` |
| `oxipad_alloc` | `(i32) -> i32` | reserve `len` bytes, return the offset |
| `oxipad_call` | `(i32, i32) -> i64` | `(ptr << 32) \| len` of the JSON response |

Requests and responses are UTF-8 JSON, e.g.
`{"command":"echo","args":{"text":"…"}}` →
`{"ok":true,"result":{"replacement":"…"}}`.
`src/lib.rs` implements this with two static buffers and no
external crates, so you can read the entire ABI in ~90 lines.
There are no host imports for network/filesystem/processes in
ABI 1: a module importing them is refused at instantiation.

## Build, sign, install

```bash
# 1. Build the wasm module (one-time target install):
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown

# 2. Assemble the bundle directory:
mkdir -p hello-bundle
cp plugin.toml hello-bundle/
cp target/wasm32-unknown-unknown/release/example_hello_plugin.wasm \
   hello-bundle/plugin.wasm

# 3. Generate your signing key and sign manifest+wasm:
(cd ../.. && cargo run -p oxi-plugin --bin oxipad-plugin-sign -- generate /tmp/hello.pk8)
(cd ../.. && cargo run -p oxi-plugin --bin oxipad-plugin-sign -- pubkey /tmp/hello.pk8)
(cd ../.. && cargo run -p oxi-plugin --bin oxipad-plugin-sign -- sign /tmp/hello.pk8 ./samples/hello-plugin/hello-bundle)

# 4. Install and run OxiPad trusting YOUR key (development):
mkdir -p ~/.local/share/oxipad/plugins/example.hello
cp hello-bundle/* ~/.local/share/oxipad/plugins/example.hello/
OXIPAD_PLUGIN_PUBKEY=<pubkey-from-step-3> oxipad
```

Then open the **Plugins** panel (or the Plugins menu): **Hello**
should offer *Say hello* and *Echo selection*.

## Verify the sample in the test suite

`crates/oxi-plugin` has an env-gated test that loads a signed
bundle through the real loader and calls both commands:

```bash
OXIPAD_SAMPLE_PLUGIN_DIR=$PWD/hello-bundle \
OXIPAD_PLUGIN_PUBKEY=<pubkey> \
cargo test -p oxi-plugin sample_plugin -- --nocapture
```

Without those variables the test skips itself, so CI stays
hermetic (no network, no user data).
