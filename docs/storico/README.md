# Storico

Documenti della prima stesura del progetto, **non modificati**. Servono come
traccia delle decisioni già prese e come fonte di dettagli tecnici ancora validi.

| File | Cos'è | Cosa resta valido | Cosa è superato |
|---|---|---|---|
| [`miraggio-v1.md`](miraggio-v1.md) | il piano strategico originale (30 mesi, 22 persone) | §3 architettura a livelli, §4 mappa modulo Python → crate, §7 plugin, §13 rischi | §0 sintesi, §2 scelta del linguaggio come premessa, §10 tabella di marcia, §12 squadra |
| [`miraggio-ai-v1.md`](miraggio-ai-v1.md) | il primo prompt per l'agente | §3 mappa del codice con le insidie, §6 ricette di traduzione, §7 aree delicate | numeri non verificati (804 test, 19 plugin), definizione di fatto troppo rigida |
| [`README-2.3.0.md`](README-2.3.0.md) | il README della versione Python | descrizione delle funzioni, installazione della 2.3.0 | tutto ciò che riguarda il futuro |

Il piano attuale è in [`../percorso.md`](../percorso.md) e
[`../miraggio.md`](../../miraggio.md); il prompt operativo è
[`../../miraggio-ai.md`](../../miraggio-ai.md).

**Regola**: se un documento di questa cartella contraddice uno dei documenti
attuali, vince il documento attuale. Se contiene un dettaglio tecnico che gli
altri non hanno (una trappola, un percorso di file, una ricetta), quel dettaglio
resta valido.
