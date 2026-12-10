# Ledger delle funzioni

> "Completa" non è una percentuale: è un elenco verificabile di funzioni, ognuna
> con uno stato e un test che esiste davvero. Il ledger è il documento che rende
> dimostrabile il requisito `C1`.

File: [`ledger.toml`](ledger.toml).

---

## 1. Da dove nascono le voci

Il ledger si semina una volta, in modo semi-automatico, da quattro fonti:

1. **I manuali** (`MANUAL_EN.md`, `MANUAL_IT.md`, `MANUAL_LATEX_*.md`): una voce
   per ogni funzione descritta in una sezione operativa.
2. **Il codice** (`ui/main_window.py`, `addAction`, `triggered.connect`): una
   voce per ogni azione raggiungibile dall'utente.
3. **Le impostazioni** (`config/settings.py`): una voce per ogni chiave.
4. **Le stringhe i18n** (`i18n/en.json`, 2064 chiavi): servono a trovare le
   funzioni che il punto 1 e 2 hanno perso.

Il seed va fatto da uno script (`tools/seed_ledger.py`, da scrivere) e poi
**rivisto a mano**: la deduplicazione automatica produce voci inutili.

---

## 2. Schema

```toml
schema = 1

[[feature]]
id = "latex.lexer"              # area.funzione, stabile, mai riusato
title = "Highlighting LaTeX"    # nome utente
area = "latex"                  # latex | editor | build | ui | plugin | data | platform
source = ["editor/lexer_latex_custom.py", "native/latex_native.cpp"]
crate = "oxi-latex-lexer"        # vuoto finché non è assegnato
state = "todo"                  # vedi §3
requirements = ["P5"]           # ID di docs/requisiti.md
tests = []                      # percorsi test che devono esistere
divergences = []                # ID in docs/divergenze.md
notes = ""
```

## 3. Stati

| Stato | Significato | Regola di validazione |
|---|---|---|
| `todo` | censita, non iniziata | — |
| `spec` | firme e comportamento scritti, nessun corpo | — |
| `test` | test portati, falliscono | i test devono esistere |
| `port` | implementazione presente, test verdi | i test devono esistere e passare |
| `review` | diff revisionato contro il Python | — |
| `done` | chiusa | test esistenti **e** verdi; requisiti soddisfatti |
| `cut` | non verrà portata | deve avere una decisione nei tagli approvati |

Il passaggio a `done` è l'unico che richiede una verifica oggettiva: **il test
esiste, il test passa, il requisito è misurato**.

## 4. Validazione in CI

`tools/ledger_check.py` (eseguibile anche a mano) verifica:

- `id` unico, formato `area.nome`, area ammessa;
- `state` nell'enum;
- ogni `requirements[*]` esiste in `docs/requisiti.md`;
- ogni `tests[*]` esiste su disco se lo stato è `test`, `port`, `review` o `done`;
- ogni `crate` esiste in `crates/` (o è nella lista dei pianificati);
- ogni `source[*]` esiste nell'albero 2.3.0;
- ogni voce `cut` ha un riferimento in `docs/decisioni.md` §4;
- nessuna voce `done` senza test;
- `divergences[*]` esistono in `docs/divergenze.md`.

```bash
python tools/ledger_check.py
# oppure in CI
python tools/ledger_check.py --strict
```

## 5. Anti-pattern

- **Il ledger come sondaggio.** Le voci non sono "quello che pensiamo serva":
  sono funzioni che esistono nella 2.3.0 o sono state esplicitamente approvate
  come nuove.
- **Il ledger come scusa.** Se una voce è troppo grande per essere verificata,
  va spezzata in sotto-voci.
- **`done` senza test.** È il modo più comune di mentire a se stessi.
- **Voci duplicate** con nomi diversi per la stessa funzione: la deduplica è
  lavoro umano, non automatico.

## 6. Rapporto col piano v1

Il piano v1 parlava di "Feature Ledger" senza schema né validazione. Qui la
differenza è che il ledger **fallisce la build** se una voce `done` non ha un
test. È questo che trasforma "completa" da aggettivo a requisito.
