# 0017 — Database: driver Rust integrati; Oracle fuori ambito

- **Stato**: accettato
- **Data**: 2026-12-13

## Contesto

Il plugin Database di NotePadPQ 2.3.x (`plugins/db_plugin.py`,
`ui/db_widget.py`) parla con SQLite (`sqlite3` della libreria standard),
PostgreSQL (`psycopg2`), MySQL/MariaDB (`mysql-connector-python`) e Oracle
(`oracledb`). I driver mancanti si installano con pip dalla «Gestione
driver…».

OxiPad aveva solo il plugin `oxipad.db` basato su `limbo` 0.0.22: SQLite,
sola lettura, niente scheda.

Opzioni per i driver in Rust (tutte compatibili con Apache-2.0):

| Database | Crate | Note |
|---|---|---|
| SQLite | `rusqlite` 0.44, feature `bundled` | MIT; SQLite 3 compilato dentro, nessuna libreria di sistema; `interrupt()` per annullare |
| SQLite | `limbo` | riscrittura in Rust ancora sperimentale (0.0.x), niente scrittura completa |
| PostgreSQL | `postgres` 0.19 | MIT/Apache; sincrono, `CancelToken` per annullare |
| MySQL/MariaDB | `mysql` 28, `minimal-rust` + `rustls-tls-ring` | MIT/Apache; niente OpenSSL né zlib di sistema; `KILL QUERY` per annullare |
| Oracle | `oracle` / `sibyl` | richiedono l'Oracle Instant Client, proprietario, installato a parte |

## Decisione

1. Il nuovo crate `oxi-db` usa `rusqlite` (con SQLite incluso), `postgres`
   e `mysql` (TLS con rustls). I driver sono compilati dentro OxiPad: la
   «Gestione driver…» mostra lo stato invece di installare con pip.
2. **Oracle è fuori ambito**: un driver Rust richiede il client
   proprietario di Oracle, che non si può distribuire con OxiPad e che
   NotePadPQ stesso non installa (`oracledb` in modalità *thin* sì, ma
   non esiste un equivalente Rust maturo). La «Gestione driver…» lo
   dice esplicitamente.
3. Il vecchio plugin `oxipad.db` (limbo, sola lettura) resta per i comandi
   da script e la riga di comando; il menu Plugin › Database apre la
   scheda nuova.

## Conseguenze

- Binario più grande: SQLite e i client dei due protocolli di rete sono compilati dentro.
- PostgreSQL senza TLS per ora (`NoTls`): va bene per server locali e
  tunnel SSH; il TLS (`postgres-rustls`) si aggiunge quando serve.
- Una connessione per scheda, aperta una volta sola (upstream ne apriva
  una nuova per ogni query).
