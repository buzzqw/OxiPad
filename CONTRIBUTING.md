# Contribuire

Grazie per l'interesse. Prima di aprire una pull request, leggi
[`miraggio-ai.md`](miraggio-ai.md) (le regole d'oro valgono anche per gli umani)
e [`docs/decisioni.md`](docs/decisioni.md): alcune scelte non si cambiano con una
PR.

## Firma dei commit (DCO)

Ogni commit deve essere firmato secondo il [Developer Certificate of
Origin 1.1](https://developercertificate.org/). Aggiungi al messaggio:

```
Signed-off-by: Nome Cognome <email@example.com>
```

Puoi farlo automaticamente con `git commit -s`. Il `Signed-off-by` dichiara che
hai il diritto di contribuire con quel codice e che accetti che venga
distribuito con la licenza del progetto.

**Perché**: il progetto può cambiare licenza o offrire licenze commerciali in
futuro. Senza un tracciamento dei diritti dei contributori, questo non sarebbe
più possibile. Se non vuoi firmare, puoi comunque aprire issue e proporre patch
in una issue senza fare una pull request.

## Licenza dei contributi

Tutto il repository è distribuito sotto **Apache-2.0** (vedi [`LICENSE`](LICENSE)
e [`NOTICE`](NOTICE)).
Con il `Signed-off-by` accetti che il tuo contributo venga distribuito con
questa licenza.

Non copiare codice 2.3.0 nei crate nuovi non per ragioni di licenza, ma perché
il porting è una riimplementazione verificata dai test: si porta il
comportamento, non il testo.

## Prima di una pull request

```bash
cargo nextest run --workspace
cargo clippy --workspace --all-features -- -D warnings
cargo fmt --check
cargo deny check
reuse lint
```

Se una di queste fallisce, la PR non è pronta. Se hai scoperto un bug nel
comportamento della 2.3.0, non correggerlo in silenzio: apri una divergenza in
[`docs/divergenze.md`](docs/divergenze.md).
