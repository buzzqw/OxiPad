# Segnalazioni del maintainer

> Sessione 2026-12-10. Le segnalazioni vengono raccolte qui mentre arrivano;
> le correzioni si applicano subito, i test completi si eseguono **alla fine**
> (istruzione esplicita del maintainer).

| # | Segnalazione | Stato | File / note |
|---|---|---|---|
| 1 | **Profili di compilazione**: completamente diversi e incompleti rispetto a NotePadPQ. OxiPad ha solo 5 motori LaTeX in un chooser; NotePadPQ ha profili completi (Python, C, C++, LaTeX pdflatex/xelatex/lualatex/tectonic/arara, Make, Bash, JavaScript, Rust, Go) con `extensions`, `compile`/`run`/`build`, `error_regex`/`error_parser`, `bib_backend`, env/hook, profili utente in `build_profiles.json`, profili di progetto in `.notepadpq-build.json`, override per estensione, scelta automatica da estensione e `% !TeX program`. | integrata su branch `integration/verify4-20261210` (merge `e35efaa`), test pendenti | `core/build_manager.py` (NotePadPQ), `ui/build_panel.py`; OxiPad `crates/oxi-build/src/profiles.rs`, `crates/oxi-desktop/src/profiles_panel.rs` |

## Rilievi aperti dalle verifiche indipendenti

| Fonte | Rilievo | Gravità | Stato |
|---|---|---|---|
| verify2 | Trova/Sostituisci è solo letterale: mancano regex, maiuscole/minuscole, parola intera, wrap, “nella selezione”, smart search (NotePadPQ `ui/find_replace.py`) | alta | da fare |
| verify2 | Spostando l’unico tab fuori da un pannello, lo split lascia un pannello “Untitled”; NotePadPQ chiude il pannello vuoto | media | da fare |
| verify2 | Sync cursore split non si propaga su spostamenti programmatici (Vai alla riga, F3, segnalibri) | media | da fare |
| verify2 | Segnalibri solo in memoria, senza indicatore nel margine | bassa | da fare |
| verify2 | GB2312 salvato come GBK (limite WHATWG/encoding_rs) | bassa | documentato |
| verify2 | Segui file solo tab attivo, non forza sola lettura/salto in fondo come NotePadPQ | bassa | da fare |
| verify2 | Spell check senza sottolineatura dal vivo | bassa | da fare |
| verify2 | Scorciatoie Cerca diverse da NotePadPQ e sostituzione in tutti i documenti assente | bassa | da fare |
| verify3 | Plugin sincroni sulla UI possono bloccare fino a 20–60 s | media | da fare |
| verify3 | Verifica toolchain troppo permissiva e senza timeout | media | da fare |
| verify3 | `% !TEX program` non rispettato nella scelta motore | media | da fare |
| verify3 | Diagnostica build senza fallback sul root del progetto | bassa | da fare |

## Audit di ripresa (2026-12-10)

- Branch `agent/verify4-20261210` integrato su master nel branch
  `integration/verify4-20261210` (merge `1f1b291`): tendine scorrevoli,
  scroll palette, ricerca rapida che prende il fuoco, gate tastiera con
  menu aperto, schede pannello sinistro a capo. Correzione in merge:
  `reStructuredText` torna `manca` (il branch lo dichiarava `ok` senza
  modifiche al lexer, che copre solo i 32 alias esportati); parità 455/464.
- Branch `agent/profiles-20261210` integrato nello stesso branch
  (merge `e35efaa`, automatico senza conflitti): profili completi
  segnalazione #1, inclusa `% !TEX program` (rilievo verify3 chiuso lato
  codice, da collaudare). Audit statico: 13 test in `oxi-build::profiles`,
  hook/env/`error_regex`/`bib_backend` cablati, nessuna definizione duplicata.
- Rilievi verify2/verify3 ricontrollati su master e confermati ancora
  aperti: Trova/Sostituisci solo letterale, segnalibri senza indicatore
  nel margine, plugin sincroni sulla UI (`run_plugin`), più gli altri in
  tabella. Suite completa da eseguire alla fine, come da istruzione.
