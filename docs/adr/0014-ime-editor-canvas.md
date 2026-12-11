# 0014 — IME per l'editor canvas via wrapper delegante, preedit in passthrough

- **Stato**: accettato
- **Data**: 2026-12-11
- **Design**: `ime-design.md` (sessione 2026-12-11, non versionato nel repo)

## Contesto

`canvas::Program` di iced 0.14 non riceve uno `Shell` nel suo `update`:
non può quindi chiamare `Shell::request_input_method`, che è l'unico modo
per abilitare l'IME (composizione CJK/dead-key) nel runtime `iced_winit`.
Gli eventi `Event::InputMethod` però arrivano già al `Program`, perché il
widget `Canvas` li inoltra senza filtro. Senza IME l'editor canvas non
accetta input composto: solo i campi `text_input` iced lo gestivano.

## Decisione

- Un wrapper `EditorWidget` (feature iced `advanced` in `oxi-editor`)
  delega tag/state/layout/draw/mouse a un `Canvas<Program>` interno —
  il nodo del `Tree` non cambia — e aggiunge solo: intercettazione degli
  eventi `InputMethod` (gate: focus widget + focus finestra + tastiera
  editor abilitata) e la richiesta `shell.request_input_method(...)` a
  ogni `RedrawRequested`, l'unico punto onorato dal runtime.
- Il `Commit` IME si mappa 1:1 su `Message::Key(KeyInput::text(..))`:
  nessuna modifica a `Editor::handle`, una sola transazione di undo,
  auto-close solo per i commit da un carattere (come un tasto normale).
- Preedit v1 in **passthrough**: passato a `InputMethod::Enabled.preedit`
  con `text_size` del font editor, disegnato dall'overlay di
  `iced_winit` (come `text_input`/`text_editor`). Niente disegno inline
  nel canvas (fase 2, solo se il test manuale con IBus/Fcitx5 lo chiede).
- Il rettangolo IME è `Editor::caret_rect(bounds)` in coordinate
  finestra, clampato nei bounds, larghezza 1.0 come in iced.
- L'editor **non** diventa `Focusable` iced in v1: il gating resta il
  flag modello `keyboard_enabled` (dialoghi aperti ⇒ tastiera spenta ⇒
  `InputMethod::Disabled`, niente contesa first-wins coi campi). Il
  `Focusable` con id univoci per split è fase 2 (§5.3 del design).
- Caret nascosto quando `editor_keyboard=false` (il `draw` guardava solo
  il focus mouse: sotto un dialogo il caret restava acceso).
- Focus iniziale in tutti i dialoghi con campo di testo: `PROMPT_INPUT`
  in ogni sito di apertura (incluse le code di `PromptSubmit` per i
  campi successivi del BibWizard e di `ChooserPick` per i prompt da
  chooser), nuovi id+focus per selettore colore, tester regex,
  LanguageTool (endpoint), AI (endpoint); formatter e tema solo id
  dinamici (dialoghi-lista, niente auto-focus). Corretto il bug latente
  per cui `SettingsFontFamilyPrompt` non spegneva la tastiera editor.

## Conseguenze

- Su X11 IBus/Fcitx5 funzionano via XIM. Il build abilita solo `x11`,
  non `wayland`: su sessione Wayland winit non emette eventi IME e
  nessun codice widget può rimediare — aggiungere la feature `wayland`
  è una decisione separata da provare su sessione reale.
- Il wrapper è un widget custom iced: un `cargo update` dei crate
  `iced_*` entro la 0.14 può rompere le firme delegate. Controllare il
  diff di `Cargo.lock` a ogni update che li tocchi.
- Esc durante la composizione: se l'IM annulla il preedit senza
  emettere un tasto, il listener globale Esc del desktop non deve
  chiudere dialoghi/find. In v1 non mitigato: da verificare a mano con
  IBus/Fcitx5 (matrice nel design, §8.2); eventuale mitigazione fase 2
  con un messaggio `PreeditChanged` pubblicato dal wrapper.

## Come si verifica

Test headless puri in `crates/oxi-editor/src/view.rs`:
`caret_rect` (no-wrap/wrap/righe piegate/clamp),
`ime_for` (gate focus-finestra/widget/tastiera, passthrough preedit),
`apply_ime` (preedit/open/close/commit → `Editor::handle`, commit vuoto,
read-only, gate dialogo). L'abilitazione reale, l'overlay winit e il
merge coi `.map()` del desktop sono verifiche manuali con un IM reale
su X11 (non automatizzabili senza server X + IM in CI).

## Come si annullerebbe

Ripristinare `Canvas::new(Program)` in `Editor::view_with` e rimuovere
`EditorWidget`: si perde solo l'IME nel canvas (i campi `text_input`
iced continuano a funzionare). Focus dialoghi e caret gate restano
utili anche senza wrapper.
