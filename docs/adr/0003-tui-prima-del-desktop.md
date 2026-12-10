# 0003 — La TUI è il primo frontend

- **Stato**: superato da `ADR-0006` (desktop-first con gpui-kit)
- **Data**: 2026-12-09
- **Decisori**: maintainer
- **Requisiti toccati**: `T5`, `P2`, `C1`, `A1`, `A3`

## Contesto

Il piano v1 mette il desktop prima della TUI. Ma il desktop è la decisione
irreversibile più costosa (`D-04`, 6–12 mesi-persona) e la più rischiosa: il
toolkit scelto (fork di GPUI) non supporta WASM e ha accessibilità debole,
cioè due requisiti dichiarati.

Il requisito che rende possibile invertire l'ordine è il **contratto
view-model**: comandi in ingresso, snapshot di stato in uscita. Se il core espone
quel contratto, ogni frontend è un adattatore.

## Opzioni

| Opzione | Pro | Contro |
|---|---|---|
| A. Desktop per primo | immagine del prodotto, screenshot di parità | valida il core solo tramite il componente più costoso e meno sperimentabile |
| B. TUI per prima | costa poco, forza il contratto view-model, dogfooding in mesi non anni, gira in CI | non testa IME/accessibilità/GPU |

## Decisione

B. Dopo i crate del core, il primo frontend è `oxi-tui` (ratatui). Il desktop
inizia quando la TUI dimostra che il contratto regge: comandi, snapshot,
decorazioni, pannelli, e il ciclo di editing completo su file grandi.

**Attenzione**: la TUI *non* sostituisce la verifica di IME, accessibilità e
rendering GPU. Quelle restano requisiti del desktop (`A1`–`A4`, `P2` sul
desktop), e il cancello del toolkit al mese 2 resta valido.

## Conseguenze

- Il dogfooding parte quando esiste un editor usabile, non quando esiste un
  toolkit.
- Il contratto view-model viene messo sotto stress presto: prima lo si rompe,
  meglio è.
- La parità visiva con la 2.x slitta, ma non è un requisito (vedi
  `requisiti.md` §9).
- Il team UI desktop non è bloccato: lavora sul cancello del toolkit in
  parallelo, con un criterio di fallimento esplicito.

## Verifica

- La TUI apre, modifica e salva un file da 1 GB rispettando `P2` e `P3`.
- La TUI gira su un server senza display, in CI, senza test manuali.
- Almeno il 30% delle voci del ledger è utilizzabile dalla TUI prima che parta
  il desktop.

## Come si annulla

Costo basso: la TUI resta un frontend tra gli altri, anche se il desktop arriva
prima del previsto.
