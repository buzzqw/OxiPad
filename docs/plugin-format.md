# Formato dei plugin OxiPad

> Stato: ABI 1, 2026-12-10. Decisione: [ADR-0012](adr/0012-plugin-abi-json-wasmi.md).

Un plugin è una directory installata in `<dati>/oxipad/plugins/<id>/`:

```text
plugin.toml    manifest dichiarativo
plugin.wasm    modulo WASM (ABI 1)
plugin.sig     firma Ed25519 di manifest+wasm (hex o base64)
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
title = "Saluta"
description = "Restituisce un saluto"
takes_selection = false
```

`schema`, `api`, `id`, `name` e `version` sono obbligatori. Gli id dei comandi
devono essere unici.

## ABI 1

Il modulo deve esportare:

| Export | Firma | Significato |
|---|---|---|
| `memory` | memoria lineare | scambio dati |
| `oxipad_abi` | `() -> i32` | deve restituire `1` |
| `oxipad_alloc` | `(i32) -> i32` | offset per la richiesta |
| `oxipad_call` | `(i32, i32) -> i64` | `(ptr << 32) \| len` della risposta |

Richiesta e risposta sono JSON UTF-8:

```json
{"command": "hello", "args": {"text": "..."}}
```

```json
{"ok": true, "result": {"replacement": "..."}}
```

`{"ok": false, "error": "..."}` produce un errore leggibile nella UI. Se il
plugin non usa `replacement`, il risultato è mostrato nel pannello Plugins.

Import host disponibili:

- `oxipad.log(ptr, len)`: aggiunge una riga ai log della chiamata;
- `oxipad.has_capability(ptr, len) -> i32`: 1 solo per una capability
  dichiarata nel manifest.

Non esistono import per rete, filesystem o processi. Un modulo che li importa
non viene istanziato: la capability è una dichiarazione, non un permesso
implicito.

## Sicurezza

- Firma obbligatoria prima della compilazione; un WASM alterato o un manifest
  modificato invalidano la firma.
- Memoria lineare limitata a 64 MiB; ogni chiamata ha un budget di fuel.
- Nessun accesso a rete/processi/filesystem nell'ABI 1.
- La chiave pubblica ufficiale si incorpora con
  `OXIPAD_PLUGIN_PUBKEY=<hex>` in build. Per sviluppo si può impostare la
  stessa variabile a runtime.

## Firma e installazione

```bash
# genera una coppia Ed25519 (scrive la chiave privata PKCS#8)
cargo run -p oxi-plugin --bin oxipad-plugin-sign -- generate mia.pk8

# mostra la chiave pubblica da incorporare
cargo run -p oxi-plugin --bin oxipad-plugin-sign -- pubkey mia.pk8

# firma manifest+wasm e scrive plugin.sig
cargo run -p oxi-plugin --bin oxipad-plugin-sign -- sign mia.pk8 ./plugins/example.hello
```

Installazione: copiare la directory in `$XDG_DATA_HOME/oxipad/plugins/`
(`~/.local/share/oxipad/plugins`). Con `OXIPAD_HOME` impostata, la cartella è
`$OXIPAD_HOME/data/plugins`.

## Plugin integrati

Sono Rust puro e usano la stessa interfaccia (`oxi_plugin::BuiltinPlugin`):

- **Text tools** (`oxipad.text`): ordina righe, righe uniche, trim, maiuscolo,
  minuscolo, Base64 encode/decode.
- **Encrypt** (`oxipad.encrypt`): cifra/decifra la selezione con le buste AEAD
  della 2.3.0 (`oxi-crypto`).
- **Git** (`oxipad.git`): status, branch, log e diff in sola lettura.
- **Hex viewer** (`oxipad.hex`): dump e decodifica esadecimale.
- **Compare** (`oxipad.compare`): diff unificato con gli appunti.
- **Formatter** (`oxipad.formatter`): rustfmt, black, prettier.
- **REST client** (`oxipad.rest`): GET dell'URL selezionato (solo rete esplicita).
- **Web search** (`oxipad.websearch`): ricerca Wikipedia.
- **LanguageTool** (`oxipad.languagetool`): controllo grammaticale via HTTP.
- **Spreadsheet CSV** (`oxipad.spreadsheet`): anteprima tabella e conversione TSV/CSV.
  L'import XLS/XLSX/ODS legge i valori salvati (non le formule) e li porta in un
  buffer CSV editabile.
- **AI** (`oxipad.ai`): endpoint OpenAI-compatibile; chiave e modello da variabili
  d'ambiente (`OXIPAD_AI_KEY`, `OXIPAD_AI_MODEL`, `OXIPAD_AI_ENDPOINT`).
- **Database** (`oxipad.db`): SQLite in Rust puro (Limbo), sola lettura.
- **FTP** (`oxipad.ftp`): elenco directory da URL `ftp://`.
- **Rich text** (`oxipad.richtext`): Markdown → HTML o testo.

I restanti plugin della 2.3.0 (AI, database, FTP, Git, PDF, spreadsheet, ...)
vanno portati uno alla volta: il contratto è questo, non un'API Qt.
