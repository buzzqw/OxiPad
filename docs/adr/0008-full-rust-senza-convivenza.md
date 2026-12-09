# 0008 — Full Rust, senza convivenza con la 2.x

- **Stato**: accettato
- **Data**: 2026-12-09
- **Decisori**: maintainer
- **Chiude**: D-01, D-02, D-05
- **Supera**: le parti di ADR-0004 sulla compatibilità bidirezionale dei formati

## Contesto

Il maintainer ha deciso di **non mantenere la convivenza** con NotePadPQ 2.x:
l'obiettivo è un editor completo in Rust. Non serve più garantire che la 3.0
riscriva formati leggibili dalla 2.x, né che i plugin Python 2.x girino
invariati. Resta obbligatoria la **migrazione una tantum** dei dati utente
esistenti: perdere impostazioni, sessioni o snippet non è accettabile.

## Decisione

### D-01 — Formati utente

- Nuovo formato **TOML versionato** per impostazioni, profili di build,
  snippet e template; sessioni in TOML/JSON con lo stesso schema logico.
- Import **una tantum** dai formati 2.x (INI/QSettings, `session.json`,
  `ui_state.json`) al primo avvio; nessuna scrittura all'indietro.
- Backup automatico prima della migrazione (S8). La migrazione è idempotente.
- I formati hanno un campo `schema`/`version`; una migrazione futura è un
  passaggio esplicito, non una riscrittura silenziosa.

### D-02 — API plugin

- I plugin integrati vengono **riscritti in Rust** e usano la stessa
  interfaccia dei plugin esterni (niente scorciatoie su `MainWindow`).
- I plugin esterni sono componenti **WASM** con permessi dichiarativi;
  niente plugin Python o JSON-RPC nella 3.0.
- I pannelli dei plugin sono **dichiarativi** (widget, non pixel), così lo
  stesso contratto può essere reso da desktop e, in futuro, da TUI/WASM.

### D-05 — Sicurezza

- Esegue codice di terze parti solo il runtime WASM, con capability esplicite
  (`fs`, `net`, `process`) e nessuna rete per default.
- I plugin esterni funzionano **solo se firmati dal maintainer**; firma
  verificata prima del caricamento.
- `\write18`/shell escape disattivati per default sui documenti aperti.
- Aggiornamenti e componenti scaricati firmati e verificati.

## Conseguenze

- Si possono eliminare i fallback Python e i bridge una volta chiusa la
  parità; fino ad allora restano come oracolo di test.
- La migrazione 2.x → 3.0 è un importatore, non un livello di compatibilità
  permanente.
- Il codice plugin integrato è più piccolo e uniforme, ma va riscritto.

## Verifica

- Test di import 2.x → 3.0 con diff semantico e backup.
- Test negativi: plugin non firmato rifiutato, permesso non dichiarato
  rifiutato, rete negata per default, `\write18` non eseguito.

## Come si annulla

L'importatore legge i formati 2.x senza modificarli: si può tornare a una
strategia di convivenza finché i file originali esistono.
