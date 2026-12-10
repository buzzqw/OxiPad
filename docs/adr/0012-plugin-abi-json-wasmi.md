# 0012 — ABI plugin JSON su wasmi

- **Stato**: accettato
- **Data**: 2026-12-10
- **Decisori**: maintainer (indicazione "plugin in Rust, leggeri e veloci")
- **Chiude**: dettaglio dell'ABI dentro D-02
- **Non supera**: ADR-0008 (full Rust, WASM firmato, capability)

## Contesto

ADR-0008 fissa le garanzie: plugin esterni solo WASM, firmati, con capability
dichiarative, niente Python. Restava aperto il formato dell'ABI. Il piano
originale citava i componenti WIT; portarli avrebbe significato aggiungere
`wasmtime` (engine C++/Rust molto grande) o `wit-bindgen` e la component model,
con un costo di build e di superficie superiore a quello del prodotto.

## Decisione

- Runtime: **wasmi 2** (interprete puro Rust, MIT/Apache-2.0), memoria limitata
  a 64 MiB e fuel per chiamata.
- ABI **JSON versionata** (versione 1) sopra la memoria lineare:
  `oxipad_abi`, `oxipad_alloc`, `oxipad_call`.
- Il plugin importa solo `oxipad.log` e `oxipad.has_capability`. Le capability
  `fs`, `net`, `process` sono dichiarate nel manifest e visibili al plugin, ma
  **non esistono import host** per usarle: un modulo che importa rete o processi
  non si istanzia. Le API concrete arriveranno come ABI 2, con sandbox dei path
  e rete off di default.
- Firma **Ed25519 obbligatoria** su `manifest.toml || plugin.wasm`, verificata
  prima della compilazione. La chiave ufficiale è incorporata in build
  (`OXIPAD_PLUGIN_PUBKEY`) oppure, per sviluppo, in `OXIPAD_PLUGIN_PUBKEY`
  d'ambiente.

## Conseguenze

- Il runtime è piccolo, deterministico e portabile (nessuna dipendenza C++).
- I plugin scritti per l'ABI 1 non usano WIT; una futura ABI WIT sarà una
  versione 2 esplicita, non una rottura silenziosa.
- I plugin integrati usano la stessa interfaccia (`BuiltinPlugin`), quindi il
  codice chiamante non distingue un integrato da un WASM firmato.
- Il limite di fuel è una misura di sicurezza, non un limite di funzionalità:
  i plugin di testo restano ben sotto il budget.

## Verifica

`crates/oxi-plugin`:
- firma valida accettata, WASM alterato rifiutato;
- modulo firmato caricato e chiamato end-to-end;
- import di rete impossibile da istanziare;
- `has_capability` vera solo per le capability dichiarate;
- loop infinito fermato dal fuel.

## Come si annulla

Si introduce l'ABI 2 (WIT o JSON estesa) mantenendo il campo `api` del manifest:
i plugin ABI 1 restano caricabili finché il runtime supporta entrambe.
