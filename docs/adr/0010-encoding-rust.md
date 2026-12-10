# 0010 — Rilevamento encoding in Rust

- **Stato**: accettato
- **Data**: 2026-12-09
- **Decisori**: maintainer
- **Chiude**: D-15
- **Requisiti toccati**: C5, S1

## Decisione

- Il rilevamento usa `encoding_rs` + `chardetng` in `oxi-encoding`.
- `chardet` Python resta solo come **oracolo di test** durante la transizione;
  non è una dipendenza della 3.0.
- L'importatore 2.x conserva l'encoding dichiarato dall'utente quando c'è;
  il rilevamento automatico si usa solo per file nuovi o privi di metadati.
- Ogni divergenza nota tra `chardet` e `chardetng` va registrata in
  `docs/divergenze.md` con un fixture che la riproduce.
- In caso di ambiguità non si sceglie un encoding "probabile" distruttivo:
  si preferisce UTF-8 stretto, poi il candidato con confidenza sufficiente,
  altrimenti si segnala e si apre in sola lettura.

## Verifica

- Corpus di file reali con encoding atteso (UTF-8, UTF-8 BOM, Latin-1,
  Windows-1252, UTF-16 LE/BE, Shift-JIS, GB18030).
- Differenziale contro `chardet` sui campioni; divergenze documentate.
- Round-trip: decodifica → salvataggio → byte identici quando non ci sono
  edit, per ogni encoding supportato.

## Come si annulla

`oxi-encoding` è un crate isolato: si può tornare a `chardet` senza toccare il
buffer o la UI.
