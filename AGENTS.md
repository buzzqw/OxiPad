# AGENTS.md

Guida rapida per agenti e per chi riprende il progetto dopo una pausa.

## Cos'è questo repository

**OxiPad** è un editor desktop Rust autonomo. Kernel, desktop, plugin e tooling
di build sono in Rust; il repository non contiene più l'applicazione Python
2.3.0 né il suo oracolo.

## Ordine di lettura

1. [`docs/stato.md`](docs/stato.md) — dove siamo e cosa è bloccato
   - lavoro in corso sui menu: [`docs/handoff-menu.md`](docs/handoff-menu.md)
2. [`docs/requisiti.md`](docs/requisiti.md) — cosa significa "fatto"
3. [`docs/decisioni.md`](docs/decisioni.md) — decisioni da non prendere da soli
4. [`docs/percorso.md`](docs/percorso.md) — fasi e gate
5. [`docs/analisi/`](docs/analisi/) — analisi tecniche e piani

## Regole

1. Non inventare comportamenti: contratti e test Rust sono la verità.
2. Non riscrivere codice che funziona.
3. Una modifica alla volta, con test mirati.
4. Non prendere decisioni irreversibili senza registrare la scelta.
5. Non dire "fatto" senza test verdi e numeri misurati.

## Comandi

```bash
cargo test --release --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
python3 tools/ledger_check.py --strict
python3 tools/ledger_acceptance.py
./install.sh                    # profilo `fast`: ricompila in pochi secondi
PROFILE=release ./install.sh    # LTO completa, ~5 min: solo per distribuire
```

Eseguibili: `target/debug/oxipad`, `target/fast/oxipad`, `target/release/oxipad`;
`install.sh` copia quello del profilo scelto in `~/.local/bin/oxipad`.

## Struttura

```text
crates/     kernel e desktop Rust
assets/     icone, desktop, traduzioni
fixtures/   dati di test e tabelle generate
docs/       documentazione operativa
samples/    documenti di esempio
tools/      script di sviluppo e verifica
legacy/     codice nativo storico congelato
```

## Licenza

Apache-2.0. Vedi [`LICENSE`](LICENSE) e [`NOTICE`](NOTICE).
