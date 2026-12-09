# 0005 — Una sola licenza per tutto il repository: Apache-2.0

- **Stato**: accettato
- **Data**: 2026-12-09
- **Decisori**: maintainer
- **Requisiti toccati**: nessuno funzionale; `D3` (ecosistema plugin) indirettamente

## Contesto

NotePadPQ 2.3.0 è distribuito con **EUPL-1.2**. Il maintainer ha raccolto un
segnale chiaro: l'EUPL **allontana**. Non è conosciuta, non ha badge su GitHub,
i legali aziendali la trattano come un rischio, e chi potrebbe scrivere plugin
chiude la pagina. Il costo di adozione è più alto del valore della protezione.

Verificato che le 702 commit della 2.x sono tutte dell'autore
(`git log --format='%an'`), che non esiste codice di terzi con header di licenza
e che non c'è codice vendored: l'autore detiene il copyright dell'intero
repository, compreso il codice 2.3.0.

Vincolo aggiuntivo del maintainer: **una sola licenza**, senza mappe per-file né
mescolanze.

## Opzioni

| Opzione | Pro | Contro |
|---|---|---|
| A. Mista (EUPL sul 2.3.0, licenza diversa sul nuovo) | fedeltà storica | mescolanza, ambiguità proprio dove serve chiarezza |
| B. **Apache-2.0** su tutto | permissiva come MIT, ma con patent grant, termini di contribuzione e tutela del marchio; standard per editor in Rust | nessun copyleft: un fork chiuso è permesso (ma non può usare il nome) |
| C. MIT su tutto | la più semplice e diffusa | nessun patent grant, nessuna clausola di marchio, ambigua sui contributi |
| D. MPL-2.0 su tutto | copyleft per file | protezione parziale (buco dei file nuovi) e attrito legale maggiore del guadagno, per un editor |
| E. Restare su EUPL-1.2 | coerenza | mantiene il problema di adozione |

## Decisione

**B. Apache-2.0 per tutto il repository**: nuova applicazione, codice 2.3.0,
documentazione, SDK dei plugin. Un solo `LICENSE`, un `NOTICE`, nessuna directory
`LICENSES/`.

Motivazione: per un editor il valore è l'insieme e l'ecosistema, non la
protezione del singolo file. Il copyleft per-file dell'MPL non impedisce
davvero i fork chiusi (le funzionalità nuove possono stare in file nuovi), mentre
il costo di attrito è reale. Apache-2.0 dà l'adozione della MIT con in più ciò che
conta per un prodotto: brevetto e marchio.

L'autore può farlo perché detiene il copyright di tutto: le versioni già
distribuite con EUPL restano EUPL *per chi le ha ricevute* (i diritti concessi
non si revocano), ma le distribuzioni future di questo repository sono
Apache-2.0.

## Conseguenze

- `LICENSE` con il testo Apache-2.0 integrale, `NOTICE` con copyright e marchio,
  `pyproject.toml` aggiornato.
- Chi fa un fork può farlo, anche chiuso, ma **non** può chiamarlo NotePadPQ
  (Apache-2.0 §6).
- `CONTRIBUTING.md` richiede `Signed-off-by` (DCO): senza tracciamento dei
  diritti non sarebbero possibili né un futuro cambio di licenza né un dual
  licensing commerciale.
- I documenti storici in `docs/storico/` non vengono riscritti: sono snapshot.
- Le release 2.x già pubblicate restano EUPL-1.2 per chi le ha scaricate.

## Verifica

- GitHub mostra il badge "Apache-2.0".
- `LICENSE`, `NOTICE`, `pyproject.toml`, `packaging/deb/build-deb.sh` e la
  documentazione sono coerenti; nessun riferimento residuo all'EUPL nelle
  metadata.

## Come si annulla

Finché tutti i contributi hanno `Signed-off-by` (o CLA), la licenza si può
cambiare in futuro con una decisione del maintainer. Dopo un cambio, le versioni
già distribuite restano con la licenza con cui sono uscite.
