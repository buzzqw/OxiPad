# Verifica

> "Fatto" non è un'opinione. Questo documento dice cosa significa, per tipo di
> crate, e come si dimostra.

---

## 1. La piramide

| Livello | Cosa verifica | Strumento | Blocca il merge? |
|---|---|---|---|
| 1. Test unitari | una funzione fa ciò che dice | `cargo nextest` | sì |
| 2. **Test differenziali** | il comportamento coincide con la 2.3.0 | harness + fixture | **sì** |
| 3. Test di proprietà | invarianti su input arbitrari | `proptest` | sì |
| 4. Fuzz | niente panic/UB su input ostili | `cargo-fuzz` | notturno |
| 5. Benchmark | le soglie `P` reggono | `criterion`/`divan` | sì, > 5% |
| 6. End-to-end | latenza e usabilità reali | harness di input sintetico | sì sui gate |
| 7. Visivo | la UI non peggiora | screenshot di regressione | dopo la UI |
| 8. Sicurezza | i test negativi di `requisiti.md` §3 | suite dedicata | sì |

Il livello 2 è quello che caratterizza questo progetto: senza di esso, il
porting è una riscrittura creativa.

---

## 2. L'oracolo

**L'oracolo è questa cartella**, non una versione "recente" scaricata. La 2.3.0
qui dentro è congelata e versionata: se cambia, cambia il contratto, e serve una
decisione.

Due modalità:

1. **In-process (Fase 0, preferita).** I test Python esistenti girano contro il
   modulo nativo tramite lo stesso `try/except` già presente. Nessun harness
   nuovo: se il test passa, il kernel è compatibile.
2. **Fixture JSON (cross-crate).** Per i crate che non hanno un binding Python
   equivalente: uno script in `tools/oracle/` esegue il modulo Python e salva
   input/output. Le fixture si versionano insieme al test.

```python
# tools/oracle/gen_<modulo>.py — eseguito nella cartella 2.3.0
import json, pathlib, sys
from core import latex_parser

out = []
for path in sorted(pathlib.Path(sys.argv[1]).rglob("*.tex")):
    text = path.read_text(encoding="utf-8", errors="replace")
    out.append({
        "file": str(path),
        "input": text,
        "output": latex_parser.scan_annotations(text),
    })
json.dump(out, open(sys.argv[2], "w"), ensure_ascii=False, indent=1, default=repr)
```

Per i moduli che dipendono da Qt: `QT_QPA_PLATFORM=offscreen`.

---

## 3. Regole dei test differenziali

1. **Stesso input, stesso output.** Se l'output differisce, si documenta in
   `divergenze.md`; non si "normalizza" mai l'output per far passare il test.
2. **Nessuna tolleranza non scritta.** "Quasi uguale" non esiste: o è uguale, o
   c'è una decisione con motivazione.
3. **Il confronto è sui dati, non sulla rappresentazione.** Offset, intervalli,
   token: si confrontano valori, non `repr`.
4. **Un test differenziale per ogni divergenza accettata**, che fissa il
   comportamento nuovo: serve a non regredire anche rispetto alla scelta fatta.

---

## 4. Fuzz

Target minimi (`cargo-fuzz`):

- parser LaTeX, tokenizer, scanner annotazioni;
- BibTeX (graffe annidate, `@string`, `@comment`, `#`);
- SyncTeX decompresso;
- decodifica encoding (BOM, UTF-16, EBCDIC, input troncato);
- buste cifrate (header, nonce, AAD, tag, payload troncato);
- protocollo plugin (JSON-RPC malformato, messaggi fuori ordine).

Obiettivo: 24 h per target a ogni release, 72 h cumulative prima della 3.0, con
**zero** crash e zero divergenze di memoria (Miri su moduli selezionati).

---

## 5. Benchmark

- `criterion` per confronti statistici, `divan` per misure rapide.
- Baseline versionata, misurata sulle macchine `REF-*` (§1 requisiti).
- Ogni PR confronta con la baseline: **> 5% di regressione su una metrica `P`
  blocca il merge**.
- Nessun benchmark su funzioni private. Se una soglia non è misurabile
  end-to-end, la funzione non è pronta.

---

## 6. Matrice CI

| Tipo di crate | Linux | Windows | macOS | wasm32 | Fuzz | Bench |
|---|---|---|---|---|---|---|
| Core puro (`oxi-text`, `oxi-latex`, `oxi-regex`…) | sì | sì | sì | **sì** | sì | sì |
| Piattaforma (`oxi-platform`) | sì | sì | sì | no | — | sì |
| Binding Python (Fase 0) | sì | sì | sì | no | sì | sì |
| Frontend TUI | sì | sì | sì | no | — | — |
| Frontend desktop | sì | sì | sì | sì (parziale) | — | sì |

Nota: "wasm32 sì" per i crate core significa che non devono tirare dentro
`tokio` runtime, `rayon` o dipendenze con `std::fs` non condizionate. I test
wasm girano in `wasm-pack test --node`.

---

## 7. Definizione di fatto (per unità di porting)

Un'unità è chiusa quando **tutti** questi punti sono veri:

- [ ] I test Python corrispondenti sono portati e passano.
- [ ] Il test differenziale sul corpus è verde, o ogni divergenza è documentata
      e approvata.
- [ ] `proptest` presente se il modulo ha invarianti; `cargo-fuzz` target se
      analizza input esterni.
- [ ] `cargo clippy --all-features -- -D warnings` pulito.
- [ ] `cargo fmt --check` pulito.
- [ ] Rustdoc per ogni elemento `pub`.
- [ ] Benchmark dentro la soglia e senza regressioni.
- [ ] `unsafe` assente (o `// SAFETY:` + test).
- [ ] Nessun `todo!()`, `unimplemented!()`, `unwrap()` non giustificato.
- [ ] Voce di ledger aggiornata con stato e link al test.

**Non richiesto per ogni unità** (per non bloccare il flusso): build su tutti i
target. La matrice §6 si applica per tipo di crate, e la CI completa gira al
merge.

**Ratchet dei lint**: nelle prime settimane `clippy::pedantic` è `warn`; ogni
crate passa a `deny` quando lo raggiunge e non torna indietro. `missing_docs`
vale `deny` solo sui crate pubblici.

---

## 8. Come si riporta lo stato al maintainer

```
Fatto:
  - oxi-regex: portato search/replace con sintassi Python
    (commit abc123). 14 test Python + 3 proptest.
Verificato:
  - cargo nextest run -p oxi-regex  → 41 test, 41 pass
  - differenziale su corpus §18    → 0 divergenze
  - bench criterion                → 0,8 ms su 100k file (obiettivo < 1 s)
Non fatto / aperto:
  - lookbehind a larghezza variabile: fancy-regex lo rifiuta.
    Divergenza #12 in docs/divergenze.md, in attesa di decisione.
Rischio:
  - il corpus §18 non copre le regex multilinea del manuale IT.
```

Niente ottimismo: un test rosso si riporta con il suo output.

---

## 9. Anti-pattern da evitare

- Tradurre un test Python che verifica un dettaglio di Qt: va riscritto per
  verificare il *comportamento*.
- Confrontare output dopo averli normalizzati (newline, spazi): nasconde i bug
  veri, che sono proprio lì.
- Scrivere un benchmark per far passare la soglia (misurare la funzione giusta).
- Aggiornare lo snapshot del test per farlo passare senza capire il diff.
