# Divergenze

> Ogni differenza di comportamento rispetto alla 2.3.0 è una decisione, non un
> incidente. Questo file è il registro. Una divergenza non documentata è un bug.

---

## 1. Tre classi di divergenza

| Classe | Definizione | Chi decide | Cosa serve |
|---|---|---|---|
| **A — Comportamento** | la funzione fa una cosa diversa | maintainer | approvazione esplicita + test che fissa il nuovo comportamento |
| **B — Output** | la funzione fa la stessa cosa ma il risultato differisce nel formato | agente, con documentazione | analisi dell'impatto utente + test sul corpus |
| **C — Bug** | la 2.3.0 sbaglia e non va replicata | maintainer | bug report, verifica, nota nel ledger |

Regola: una classe A non si sceglie mai in fase di porting. Una classe C non si
corregge in silenzio.

---

## 2. Sostituzioni note (policy a priori)

Prima ancora di incontrare il caso, si decide come trattarlo. Serve a evitare
che ogni agente scelga da solo.

| Ambito | 2.3.0 | 3.0 | Classe attesa | Policy |
|---|---|---|---|---|
| Regex | `re` (Python) | `regex` + `fancy-regex` | B | compatibilità per costruzione; differenze su `\b`, case folding, condizionali → DIV documentate, avviso nella UI |
| Markdown | `markdown` | `comrak` | B | l'HTML può differire; il preview deve restare corretto; corpus di confronto |
| Encoding | `chardet` | `chardetng` | B | sul corpus le scelte devono coincidere; in caso di dubbio, encoding esplicito |
| Diff | `difflib` | `imara-diff` | B | gli hunk possono raggrupparsi diversamente: si confrontano le modifiche, non i blocchi |
| Highlight codice | Pygments | tree-sitter | B | i confini dei token cambiano; conta la mappa stile→token semantico |
| PDF | PyMuPDF (AGPL) | pdfium + hayro | B | ordine di estrazione del testo diverso; la ricerca per stringa deve restare stabile |
| Spellcheck | `pyspellchecker` | `spellbook` | B | dizionari e suggerimenti diversi per costruzione |
| Formule spreadsheet | `openpyxl` (valori) | IronCalc | B / taglio | se il motore non è un requisito, si legge il valore salvato |
| DOCX | `mammoth` | `docx-rs` | B | impaginazione diversa; il testo deve coincidere |
| Header cifrati | `cryptography` | RustCrypto | **A** | byte per byte: se non coincide, non si rilascia (requisito S10) |

---

## 3. Registro

| ID | Ambito | Classe | Cosa differisce | Impatto utente | Stato | Test |
|---|---|---|---|---|---|---|
| DIV-001 | regex | B | Case folding Unicode e `\b` in casi limite | ricerca può trovare/non trovare casi rari | prevista | — |
| DIV-002 | markdown | B | HTML generato da `comrak` vs `markdown` | preview leggermente diverso | prevista | — |
| DIV-003 | encoding | B | Scelta dell'encoding su file ambigui | possibile riapertura con encoding diverso | prevista | — |
| DIV-004 | diff | B | Raggruppamento degli hunk | vista di confronto diversa | prevista | — |
| DIV-005 | highlight | B | Confini dei token | colorazione di un caso limite diversa | prevista | — |
| DIV-006 | pdf | B | Ordine di estrazione del testo | selezione/ricerca su PDF patologici | prevista | — |
| DIV-007 | spellcheck | B | Suggerimenti e dizionari | correzioni proposte diverse | prevista | — |
| DIV-008 | spreadsheet | B | Valutazione delle formule | se il motore non c'è, solo valori salvati | prevista | — |
| DIV-011 | regex | B | `$` in Python corrisponde anche prima del newline finale; in Rust solo a fine testo | una ricerca `foo$` su testo con newline finale può non trovare l'ultima riga | prevista | da aggiungere |
| DIV-012 | regex | B | Case folding con IGNORECASE: Python fa corrispondere `[a-z]` con `İ` (e simili), il crate `regex` no | ricerca case-insensitive su caratteri con folding speciale | accettata | `tests/test_pq_regex_compat.py::test_dotted_capital_i_divergence_is_documented` |
| DIV-013 | project | B | I file letti dal kernel `oxi-latex-project` sono decodificati come UTF-8 con replacement; il Python usa `chardet`/marker | un sorgente non UTF-8 con comandi o commenti nei byte non ASCII | accettata finché l'encoding non passa al kernel | `tests/test_pq_latex_project_native.py` |
| DIV-010 | crypto | B | Solo per XOR: con password vuota il Python solleva `ZeroDivisionError`, il kernel Rust un errore esplicito. Sulle buste AEAD il binding Rust solleva lo stesso `InvalidTag` del Python (verificato da `tests/test_pq_crypto_native.py` e `test_spreadsheet_db_workers.py`) | nessuno: entrambi sono eccezioni gestite dalla UI | accettata | `tests/test_pq_crypto_native.py` |
| DIV-014 | encoding | B | Etichette WHATWG di `encoding_rs`: dove `chardet` 5.2.0 dice `ISO-8859-1` il kernel dice `windows-1252`, dove dice `GB2312` il kernel dice `GBK`. I byte decodificati coincidono (windows-1252 di `encoding_rs` mappa 0x80–0x9F senza buchi, round-trip identico) | nome mostrato nella statusbar diverso; nessuna perdita di dati | accettata | `crates/oxi-encoding/tests/detect.rs::chardet_agrees_except_documented_divergences` |
| DIV-015 | encoding | C | GB18030 con caratteri fuori da GBK (sequenze a 4 byte, es. `𠀀`): `chardet` dice `GB2312`, la decodifica fallisce e la 2.3.0 ripiega su `Latin-1` (mojibake). Il kernel prova GBK poi gb18030 e sceglie quello che ricostruisce i byte: `gb18030` | il file cinese si apre leggibile invece che in Latin-1 | **approvata (ADR-0010, 2026-12-09)** | fixture `gb18030.bin`, `tests/detect.rs::corpus_matches_expected_labels_and_round_trips` |
| DIV-016 | encoding | B | Testo russo KOI8-R: `chardet` dice `KOI8-R`, `chardetng` `KOI8-U`. Lettere identiche; differiscono 8 byte (0xA4, 0xA6, 0xA7, 0xAD, 0xB4, 0xB6, 0xB7, 0xBD: pseudografica in KOI8-R, lettere ucraine in KOI8-U). Round-trip identico | solo un file KOI8-R con caratteri di riquadro li vede come lettere ucraine | accettata | `tests/detect.rs::koi8_u_differs_from_koi8_r_only_on_box_drawing` |
| DIV-017 | encoding | A (ADR-0010) | Candidato non sicuro: la 2.3.0 ripiega sempre su un encoding che decodifica (alla fine `Latin-1`), il kernel segnala `needs_review` e chiede la sola lettura quando il candidato di `chardetng` non supera decodifica stretta + round-trip. Esempio: Shift_JIS con un byte orfano finale → 2.3.0 `LATIN-1` (mojibake), kernel `Shift_JIS` in revisione | il file si apre in sola lettura con U+FFFD invece che in mojibake modificabile | decisa da ADR-0010; cablaggio UI da fare | `tests/detect.rs::unsafe_candidate_needs_review` |
| DIV-018 | highlight codice | B | La finestra di OxiPad riparte dall'ultima riga vuota entro 400 righe/64 KiB; un blocco di commento o una stringa che attraversa quel limite può essere colorato come se fosse a inizio file | solo colore, nessun dato: file di codice molto densi o con blocchi lunghissimi | accettata come limite della finestra; si chiude con i checkpoint di stato in `oxi-syntax` | `crates/oxi-editor/src/highlight.rs::code_window_matches_the_full_document` |
| DIV-019 | build | B | OxiPad aggiunge la chiave `build/engine` (`latexmk`/`pdflatex`) non presente in `config/settings.py`; è un profilo rapido, non sostituisce i profili completi della 2.3.0 | l'utente può scegliere il motore predefinito; i profili avanzati restano da portare | prevista | `crates/oxi-desktop/src/settings.rs::settings_round_trip_through_toml` |
| DIV-009 | highlight LaTeX | C | Il C++ in modalità math usa `{newline, $, \\}` come set di stop; la reference Python usa l'insieme completo `%\\${}[]` più newline. Esempio: `$}%` → Python colore 4 (commento) su `%`, C++ colore 5 (math) | nessuno se il kernel è Rust o Python; il C++ tenuto in uso non colora il commento dentro la math dopo una graffa | **nota, C++ congelato** | `tests/test_pq_latex_native.py::test_cpp_known_divergence_is_documented` |

Quando una divergenza diventa reale, si aggiungono: input concreto, output
Python, output Rust, motivazione, approvazione e link al test che la fissa.

---

## 4. Come si registra (procedura)

1. Riproduci con un input minimo che stia in un test.
2. Classifica (A, B o C) e proponi la policy.
3. Se B: scrivi il test che documenta la differenza, aggiorna il registro,
   aggiungi l'ID al ledger (`divergences = ["DIV-00x"]`).
4. Se A o C: **fermati** e chiedi al maintainer. Non mergiare.

---

## 5. Cosa non è una divergenza

- Un bug introdotto dal porting: si corregge, non si documenta.
- Una scelta di stile o di architettura.
- Una funzione nuova: non è una divergenza, è una funzione fuori dal ledger (e va
  approvata).
