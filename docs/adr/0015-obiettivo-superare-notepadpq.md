# 0015 — Obiettivo: superare NotePadPQ, non solo raggiungerlo

- **Stato**: accettato
- **Data**: 2026-12-12

## Contesto

Il piano di parità (`claude-oxipad.md`) nasce come analisi delle mancanze
rispetto a NotePadPQ 2.3.2. Raggiungere «le stesse voci di menu» non basta:
una voce può esistere, essere ridotta, non essere idempotente o costare più
risorse dell'originale. La richiesta esplicita è che OxiPad diventi un
**valido sostituto** di NotePadPQ e degli editor affermati, con particolare
attenzione a LaTeX, e che sia **migliore** per efficienza, funzioni e grafica.

## Decisione

L'obiettivo di OxiPad è, da oggi, questo e non la sola parità:

1. **Funzioni almeno equivalenti e idempotenti.** Ogni comando deve poter
   essere ripetuto senza effetti collaterali (salvo quelli voluti), conservare
   selezione/cursore/undo come l'originale e non perdere dati. Una versione
   ridotta si dichiara «parziale», mai «chiusa».
2. **Grafica almeno equivalente.** Confronto affiancato con NotePadPQ per
   ogni area (finestra, menu, barre, dialoghi, pannelli, tema): stesse
   etichette, icone, ordine, spaziature, colori e stati; le differenze
   volute vanno scritte e motivate.
3. **Prestazioni migliori, misurate.** Avvio, latenza tasto→pixel, RAM a
   vuoto e su file grandi, CPU inattiva e durante la digitazione. OxiPad
   deve stare **sotto** NotePadPQ nei consumi e non peggiorare i numeri
   già misurati; ogni ottimizzazione va registrata con la misura prima/dopo.
4. **LaTeX di prima classe.** Lexer, struttura, compilazione, SyncTeX,
   log/errori, riferimenti, ambiente e tabelle sono la priorità quando una
   scelta è ambigua.
5. **Prova per ogni chiusura.** Un punto è chiuso solo con: test del
   comportamento (non dell'invocazione), verifica visiva quando l'aspetto
   conta, e numeri CPU/RAM quando la modifica tocca il percorso caldo.
   I punti già chiusi vengono ricontrollati a ogni milestone; una
   regressione riapre il punto.

## Conseguenze

- Il documento `claude-oxipad.md` resta il registro operativo; questo ADR
  è il criterio con cui giudicarlo.
- Le verifiche esterne (LibreOffice per DOCX/ODT, `pdftotext` per i PDF,
  NotePadPQ sotto Xvfb per il confronto) fanno parte della prova, non sono
  extra.
- Le risorse sono un requisito: nessuna funzione nuova può essere pagata
  con I/O, processi o rete nel thread UI, né con lavoro proporzionale al
  file invece che alle righe visibili.
