# 0001 — I requisiti prima del linguaggio

- **Stato**: accettato
- **Data**: 2026-12-09
- **Decisori**: maintainer
- **Requisiti toccati**: tutti

## Contesto

Il piano v1 (`docs/storico/miraggio-v1.md`) sceglie il linguaggio al §2, con una
tabella comparativa Rust/Go, e arriva ai requisiti veri solo al §8. Di quei
requisiti, solo "veloce" è definito con numeri e una condizione di misura;
"sicura" non è definita affatto, "leggera" lo è senza condizioni, "completa" è
una tautologia ("Feature Ledger al 100%").

Il risultato è che venti pagine del piano discutono una decisione **reversibile**
(il linguaggio dei kernel nativi si cambia in settimane) e una riga una
decisione **irreversibile** (il formato dei file utente).

## Opzioni

| Opzione | Pro | Contro |
|---|---|---|
| A. Tenere il piano v1 così com'è | già scritto, entusiasmante | le decisioni irreversibili restano implicite; "sicura" e "completa" restano non verificabili |
| B. Riscrivere prima i requisiti, poi le decisioni, poi il linguaggio | ogni soglia è verificabile; il linguaggio diventa una conseguenza | 1–2 settimane di lavoro prima della prima riga di codice |

## Decisione

B. L'ordine è: **requisiti → decisioni (reversibili/irreversibili) → percorso →
linguaggio**. Il linguaggio non compare come premessa in nessun documento; dove
serve, è una scelta registrata con motivazione e costo di cambio.

## Conseguenze

- `docs/requisiti.md` è il primo documento da leggere e da approvare.
- Ogni soglia ha una condizione di misura e una macchina di riferimento.
- Il linguaggio (Rust) resta la scelta, ma argomentata con l'ecosistema che
  soddisfa i requisiti, non con una tabella di stelle.
- Una decisione irreversibile senza ADR approvato blocca il lavoro.

## Verifica

Nessun requisito del documento è del tipo "deve essere veloce": tutti hanno ID,
soglia e metodo. Il controllo è: prendere un requisito a caso e chiedersi "come
lo misuro?" — deve esserci una risposta scritta.

## Come si annulla

Tornare al piano v1: costo zero, ma si perdono le soglie verificate.
