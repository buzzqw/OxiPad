# Spike: syntect come backend di sintassi

Data: 2026-12-10. Crate: `oxi-syntect` (fuori dalla build predefinita).

## Configurazione

`syntect 5.3` con feature **`default-fancy`**: usa `fancy-regex` (Rust puro),
non Oniguruma/C. Grammatiche Sublime/TextMate incluse in syntect.

## Copertura delle 12 lingue 2.3.0

| Linguaggio | syntect |
|---|---|
| Go | sì |
| Rust | sì |
| PHP | sì |
| Scala | sì |
| R | sì |
| Haskell | sì |
| Swift | **mancante** |
| Kotlin | **mancante** |
| Dart | **mancante** |
| Elixir | **mancante** |
| Julia | **mancante** |
| TOML | **mancante** |

## Prestazioni (8 KB, `cargo run --release -p oxi-syntect --example bench`)

| Linguaggio | Tempo | % byte colorati |
|---|---:|---:|
| Haskell | 10,5 ms | 29,7% |
| PHP | 17,3 ms | 0,0% (campione non PHP) |
| R | 34,7 ms | 15,6% |
| Go | 41,8 ms | 55,8% |
| Rust | 52,2 ms | 57,1% |
| Scala | 130,5 ms | 31,2% |

`oxi-syntax` (Pygments reimplementato in Rust) è ≤3,5 ms sulle stesse dimensioni
e copre tutte le 12 lingue.

## Conclusione

- syntect **non sostituisce** `oxi-syntax`: copertura incompleta e 3–40× più
  lento sui campioni.
- Resta utile solo come backend opzionale futuro per grammatiche VS Code non
  presenti in `oxi-syntax`, dietro feature/plugin e con mappa scope→stile.
- LaTeX resta sul lexer dedicato `oxi-latex-lexer`.
- Pygments non è un runtime: è solo l'oracolo/fixture da cui sono state esportate
  le tabelle usate dall'interprete Rust.
