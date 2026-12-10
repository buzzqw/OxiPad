# Segnalazioni del maintainer

> Sessione 2026-12-10. Le segnalazioni vengono raccolte qui mentre arrivano;
> le correzioni si applicano subito, i test completi si eseguono **alla fine**
> (istruzione esplicita del maintainer).

| # | Segnalazione | Stato | File / note |
|---|---|---|---|
| 1 | **Profili di compilazione**: completamente diversi e incompleti rispetto a NotePadPQ. OxiPad ha solo 5 motori LaTeX in un chooser; NotePadPQ ha profili completi (Python, C, C++, LaTeX pdflatex/xelatex/lualatex/tectonic/arara, Make, Bash, JavaScript, Rust, Go) con `extensions`, `compile`/`run`/`build`, `error_regex`/`error_parser`, `bib_backend`, env/hook, profili utente in `build_profiles.json`, profili di progetto in `.notepadpq-build.json`, override per estensione, scelta automatica da estensione e `% !TeX program`. | in corso | `core/build_manager.py` (NotePadPQ), `ui/build_panel.py`; OxiPad `crates/oxi-build/src/lib.rs`, `crates/oxi-desktop/src/main.rs`, `menu.rs` |
