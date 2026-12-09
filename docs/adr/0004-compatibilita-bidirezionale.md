# 0004 — Compatibilità bidirezionale con i formati 2.x

- **Stato**: accettato
- **Data**: 2026-12-09
- **Decisori**: maintainer
- **Requisiti toccati**: `D1`, `D2`, `S7`, `S8`, `C5`

## Contesto

Il piano v1 prevede 12 mesi di manutenzione della 2.x dopo il rilascio della 3.0
e, insieme, la migrazione delle impostazioni da QSettings/INI a TOML "versionato
con migrazioni". Le due promesse sono in conflitto: se la 3.0 scrive solo TOML,
un utente che torna alla 2.x perde impostazioni, sessioni e profili.

Inoltre i formati contengono dati che l'utente non può ricostruire: layout del
tiling, buffer non salvati, cronologia, lista dei plugin disabilitati e fidati.

## Opzioni

| Opzione | Pro | Contro |
|---|---|---|
| A. TOML come unica fonte di verità, migrazione a senso unico | formato moderno, pulito | rompe la promessa di 12 mesi; rischio di perdita dati reale |
| B. INI/QSettings resta la fonte di verità durante la sovrapposizione; TOML è una vista derivata | bidirezionale per costruzione, zero perdita | due formati da mantenere per un periodo |
| C. Scrittura di entrambi i formati a ogni salvataggio | bidirezionale | rischio di divergenza tra i due; più codice |

## Decisione

B. Durante il periodo di sovrapposizione:

- I file 2.x restano la **fonte di verità** e non vengono riscritti in un formato
  nuovo.
- La 3.0 legge i file 2.x e mantiene lo stato nuovo in un file separato; ciò che
  ha un equivalente 2.x viene scritto anche lì, in modo fedele.
- Ogni scrittura è atomica con backup (`S7`, `S8`).
- Il test di round-trip `2.x → 3.0 → 2.x` è obbligatorio in CI.

Alla fine della manutenzione 2.x si può passare a TOML come fonte di verità, con
una migrazione documentata e irreversibile solo allora.

## Conseguenze

- Più lavoro ora (importatore e scrittore fedeli), meno rischio di perdita dati.
- Il formato TOML non è un requisito: è un dettaglio interno rimandabile.
- Il dizionario i18n resta in JSON (`decisioni.md`, D-11): stessa logica.

## Verifica

Test su profili reali: dopo `2.x → 3.0 → 2.x`, il diff semantico dei campi è
vuoto; nessun file utente originale viene sovrascritto senza backup.

## Come si annulla

Dopo la fine della manutenzione 2.x: si dichiara TOML fonte di verità e si
rimuove lo scrittore INI, con una release di transizione.
