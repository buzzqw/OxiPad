//! Test puri (nessuna GPU): movimento, selezione, edit, undo/redo, scroll.

use crate::{ByteOffset, Editor, HighlightMode, Key, KeyInput, Message, Selection};

fn key(editor: &mut Editor, key: Key) -> bool {
    editor.handle(Message::Key(KeyInput::new(key)))
}

fn shift(editor: &mut Editor, key: Key) -> bool {
    editor.handle(Message::Key(KeyInput::new(key).shift()))
}

fn ctrl(editor: &mut Editor, c: &str) -> bool {
    editor.handle(Message::Key(KeyInput::text(c).ctrl()))
}

fn ctrl_key(editor: &mut Editor, key: Key) -> bool {
    editor.handle(Message::Key(KeyInput::new(key).ctrl()))
}

fn ctrl_shift_key(editor: &mut Editor, key: Key) -> bool {
    editor.handle(Message::Key(KeyInput::new(key).ctrl().shift()))
}

fn typed(editor: &mut Editor, text: &str) {
    for c in text.chars() {
        editor.handle(Message::Key(KeyInput::text(c.to_string())));
    }
}

fn at(offset: u64) -> ByteOffset {
    ByteOffset(offset)
}

#[test]
fn marchi_toggle_e_occorrenze_parola() {
    let mut e = Editor::from_text("foo bar foo baz foo\n");
    e.set_selection(Selection {
        anchor: at(0),
        head: at(3),
    });
    assert!(e.mark_selection(1));
    assert_eq!(e.marks(), &[(0, 3, 1)]);
    assert!(!e.mark_selection(1), "secondo tocco rimuove il marchio");
    assert!(e.marks().is_empty());
    // Senza selezione: tutte le occorrenze intere della parola.
    e.set_selection(Selection::caret(at(1)));
    let count = e.mark_word_at_cursor(2);
    assert_eq!(count, 3);
    assert_eq!(e.marks(), &[(0, 3, 2), (8, 11, 2), (16, 19, 2)]);
    e.clear_marks();
    assert!(e.marks().is_empty());
}

#[test]
fn marchi_slitano_con_le_modifiche() {
    let mut e = Editor::from_text("hello world\n");
    e.set_selection(Selection {
        anchor: at(6),
        head: at(11),
    });
    assert!(e.mark_selection(3));
    e.set_selection(Selection::caret(at(0)));
    assert!(e.insert(">> "));
    assert_eq!(e.marks(), &[(9, 14, 3)]);
    // Edit dentro il marchio: cade.
    e.set_selection(Selection {
        anchor: at(9),
        head: at(10),
    });
    assert!(e.insert("X"));
    assert!(e.marks().is_empty());
}

#[test]
fn frecce_rispettano_i_confini_utf8() {
    let mut e = Editor::from_text("aè日🙂b");
    let mut seen = vec![e.cursor().0];
    for _ in 0..6 {
        key(&mut e, Key::Right);
        seen.push(e.cursor().0);
    }
    assert_eq!(seen, [0, 1, 3, 6, 10, 11, 11]);
    for _ in 0..5 {
        key(&mut e, Key::Left);
    }
    assert_eq!(e.cursor(), at(0));
}

#[test]
fn su_giu_conservano_la_colonna_desiderata() {
    let mut e = Editor::from_text("abcdef\nxy\nàèìòùz");
    key(&mut e, Key::End); // colonna 6
    key(&mut e, Key::Down);
    assert_eq!(e.cursor_position(), (1, 2));
    key(&mut e, Key::Down);
    assert_eq!(e.cursor_position(), (2, 6));
    assert_eq!(e.cursor(), at(10 + 11)); // 5 vocali da 2 byte + 'z'
    key(&mut e, Key::Up);
    key(&mut e, Key::Up);
    assert_eq!(e.cursor(), at(6));
    // Su dalla prima riga non si muove.
    assert!(!key(&mut e, Key::Up));
}

#[test]
fn home_end_e_ctrl() {
    let mut e = Editor::from_text("uno\ndue\ntre");
    key(&mut e, Key::Down);
    key(&mut e, Key::Right);
    key(&mut e, Key::End);
    assert_eq!(e.cursor(), at(7));
    key(&mut e, Key::Home);
    assert_eq!(e.cursor(), at(4));
    e.handle(Message::Key(KeyInput::new(Key::End).ctrl()));
    assert_eq!(e.cursor(), at(11));
    e.handle(Message::Key(KeyInput::new(Key::Home).ctrl()));
    assert_eq!(e.cursor(), at(0));
}

#[test]
fn shift_estende_e_freccia_collassa() {
    let mut e = Editor::from_text("ciao mondo");
    for _ in 0..4 {
        shift(&mut e, Key::Right);
    }
    assert_eq!(
        e.selection(),
        Selection {
            anchor: at(0),
            head: at(4)
        }
    );
    assert_eq!(e.selected_text(), "ciao");
    key(&mut e, Key::Left);
    assert_eq!(e.selection(), Selection::caret(at(0)));
    shift(&mut e, Key::End);
    key(&mut e, Key::Right);
    assert_eq!(e.selection(), Selection::caret(at(10)));
}

#[test]
fn digitare_sostituisce_la_selezione() {
    let mut e = Editor::from_text("ciao mondo");
    shift(&mut e, Key::End);
    for _ in 0..5 {
        shift(&mut e, Key::Left);
    }
    assert_eq!(e.selected_text(), "ciao ");
    typed(&mut e, "è");
    assert_eq!(e.text(), "èmondo");
    assert_eq!(e.cursor(), at(2));
    assert_eq!(e.buffer().text(), "èmondo");
}

#[test]
fn backspace_delete_e_invio() {
    let mut e = Editor::from_text("a日b");
    key(&mut e, Key::End);
    key(&mut e, Key::Left);
    key(&mut e, Key::Backspace);
    assert_eq!(e.text(), "ab");
    assert_eq!(e.cursor(), at(1));
    key(&mut e, Key::Delete);
    assert_eq!(e.text(), "a");
    assert!(!key(&mut e, Key::Delete));
    key(&mut e, Key::Enter);
    typed(&mut e, "c");
    assert_eq!(e.text(), "a\nc");
    assert_eq!(e.cursor_position(), (1, 1));
    key(&mut e, Key::Home);
    key(&mut e, Key::Backspace);
    assert_eq!(e.text(), "ac");
    key(&mut e, Key::Home);
    assert!(!key(&mut e, Key::Backspace));
}

#[test]
fn crlf_e_un_solo_passo() {
    let mut e = Editor::from_text("ab\r\ncd");
    key(&mut e, Key::End);
    assert_eq!(e.cursor(), at(2));
    key(&mut e, Key::Right);
    assert_eq!(e.cursor(), at(4));
    key(&mut e, Key::Backspace);
    assert_eq!(e.text(), "abcd");
    key(&mut e, Key::Enter);
    // Invio usa il terminatore del file... che ora non ne ha più: `\n`.
    assert_eq!(e.text(), "ab\ncd");

    let mut e = Editor::from_text("x\r\ny");
    key(&mut e, Key::End);
    key(&mut e, Key::Enter);
    assert_eq!(e.text(), "x\r\n\r\ny");
    assert_eq!(e.line_text(1), "");
    // Il cursore non finisce mai tra `\r` e `\n`.
    e.set_selection(Selection::caret(at(2)));
    assert_eq!(e.cursor(), at(1));
}

#[test]
fn undo_redo_una_transazione_per_tasto() {
    // Digitazione ravvicinata raggruppata (300 ms): «àb» è un solo passo
    // di undo, come in Zed/Notepad; il redo li ripristina insieme.
    let mut e = Editor::from_text("x");
    key(&mut e, Key::End);
    typed(&mut e, "àb");
    assert_eq!(e.text(), "xàb");
    let rev = e.revision();
    assert!(ctrl(&mut e, "z"));
    assert_eq!(e.text(), "x");
    assert_eq!(e.cursor(), at(1));
    assert!(!ctrl(&mut e, "z"));
    assert!(ctrl(&mut e, "y"));
    assert_eq!(e.text(), "xàb");
    assert_eq!(e.cursor(), at(4));
    assert!(e.revision() > rev);
    // Con una barriera esplicita i tasti tornano passi separati.
    e.set_selection(Selection::caret(at(4)));
    e.break_undo_group();
    typed(&mut e, "c");
    assert_eq!(e.text(), "xàbc");
    assert!(ctrl(&mut e, "z"));
    assert_eq!(e.text(), "xàb");
    assert!(ctrl(&mut e, "z"));
    assert_eq!(e.text(), "x");
    // Una nuova modifica svuota il redo.
    ctrl(&mut e, "z");
    typed(&mut e, "q");
    assert!(!ctrl(&mut e, "y"));
    assert_eq!(e.text(), "xq");
}

#[test]
fn modificato_si_spegne_tornando_allo_stato_salvato() {
    let mut e = Editor::from_text("abc");
    assert!(!e.is_modified(), "appena aperto non è modificato");
    e.insert("x");
    assert!(e.is_modified());
    assert!(e.undo());
    assert!(
        !e.is_modified(),
        "undo allo stato salvato spegne il modificato"
    );
    assert!(e.redo());
    assert!(e.is_modified());
    // Salva qui, torna indietro e riscrivi un ramo diverso: lo stato
    // salvato non è più raggiungibile, resta modificato per sempre.
    e.mark_saved();
    assert!(!e.is_modified());
    assert!(e.undo());
    assert!(e.is_modified());
    e.insert("y");
    assert!(e.is_modified());
    assert!(e.undo());
    assert!(e.is_modified(), "branch sotto il salvataggio: mai più pari");
    assert!(e.redo());
    assert!(e.is_modified());
    e.mark_saved();
    assert!(!e.is_modified());
}

#[test]
fn undo_ripristina_la_selezione_sostituita() {
    let mut e = Editor::from_text("abc");
    ctrl(&mut e, "a");
    assert_eq!(e.selected_text(), "abc");
    typed(&mut e, "z");
    assert_eq!(e.text(), "z");
    e.undo();
    assert_eq!(e.text(), "abc");
    assert_eq!(e.selected_text(), "abc");
}

#[test]
fn click_drag_e_tab() {
    let mut e = Editor::from_text("\tab\ncd");
    // Tab di 4 colonne: colonna 1 → prima del tab, 3 → dopo.
    e.handle(Message::Click {
        line: 0,
        column: 1,
        extend: false,
    });
    assert_eq!(e.cursor(), at(0));
    e.handle(Message::Click {
        line: 0,
        column: 3,
        extend: false,
    });
    assert_eq!(e.cursor(), at(1));
    e.handle(Message::Click {
        line: 0,
        column: 5,
        extend: false,
    });
    assert_eq!(e.cursor(), at(2));
    e.handle(Message::Drag {
        line: 9,
        column: 99,
    });
    assert_eq!(
        e.selection(),
        Selection {
            anchor: at(2),
            head: at(6)
        }
    );
    e.handle(Message::Click {
        line: 0,
        column: 0,
        extend: true,
    });
    assert_eq!(e.selection().head, at(0));
    assert_eq!(e.selection().anchor, at(2));
}

#[test]
fn scroll_pagine_e_cursore_visibile() {
    let text: String = (0..200).map(|i| format!("riga {i}\n")).collect();
    let mut e = Editor::from_text(&text);
    e.set_viewport(50, 80);
    assert_eq!(e.line_count(), 201);
    e.handle(Message::Scroll { lines: 0.5 });
    assert_eq!(e.top_line(), 0);
    e.handle(Message::Scroll { lines: 0.6 });
    assert_eq!(e.top_line(), 1);
    e.handle(Message::Scroll { lines: 1000.0 });
    assert_eq!(e.top_line(), 151);
    e.handle(Message::Scroll { lines: -1000.0 });
    assert_eq!(e.top_line(), 0);

    key(&mut e, Key::PageDown);
    assert_eq!(e.cursor_position().0, 49);
    assert_eq!(e.top_line(), 49);
    shift(&mut e, Key::PageUp);
    assert_eq!(e.cursor_position().0, 0);
    assert_eq!(e.top_line(), 0);
    assert_eq!(e.selection().anchor.0, text.find("riga 49").unwrap() as u64);

    e.handle(Message::Key(KeyInput::new(Key::End).ctrl()));
    assert_eq!(e.cursor_position(), (200, 0));
    assert_eq!(e.top_line(), 151);
}

#[test]
fn scroll_orizzontale_segue_il_cursore() {
    let mut e = Editor::from_text(&"x".repeat(300));
    e.set_viewport(10, 80);
    key(&mut e, Key::End);
    assert_eq!(e.left_column(), 221);
    assert_eq!(e.visible_segment(0, 221, 80).len(), 79);
    key(&mut e, Key::Home);
    assert_eq!(e.left_column(), 0);
}

#[test]
fn segmento_visibile_e_colonne_di_selezione() {
    let mut e = Editor::from_text("a\tb日\nzz");
    assert_eq!(e.visible_segment(0, 0, 80), "a   b日");
    assert_eq!(e.visible_segment(0, 2, 3), "  b");
    assert_eq!(e.selection_columns(0), None);
    // Selezione da 'b' fino a dopo il primo 'z'.
    e.set_selection(Selection {
        anchor: at(2),
        head: at(8),
    });
    assert_eq!(e.selection_columns(0), Some((4, 8)));
    assert_eq!(e.selection_columns(1), Some((0, 1)));
    // Click a metà del gutter/testo.
    let x = e.text_origin_x() + 4.4 * e.metrics().char_width;
    assert_eq!(e.cell_at(x, e.metrics().row_height * 1.5), (1, 4));
}

#[test]
fn file_utf8_multibyte_aperto_e_modificato() {
    let dir = std::env::temp_dir().join(format!("oxi-editor-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("multibyte.txt");
    std::fs::write(&path, "prima riga\nperché 日本語 🙂\nultima\n").unwrap();

    let mut e = Editor::open(&path).unwrap();
    assert_eq!(e.line_count(), 4);
    key(&mut e, Key::Down);
    key(&mut e, Key::End);
    assert_eq!(e.cursor_position(), (1, 16));
    key(&mut e, Key::Backspace); // via 🙂 (4 byte)
    shift(&mut e, Key::Left);
    typed(&mut e, "→ ok");
    // Riga 1 cambiata, le altre no.
    assert_eq!(e.line_text(1), "perché 日本語→ ok");
    assert_eq!(e.line_text(0), "prima riga");
    assert_eq!(e.line_text(2), "ultima");
    assert_eq!(e.buffer().text(), "prima riga\nperché 日本語→ ok\nultima\n");
    // Undo di tutti i tasti riporta al file originale.
    while e.undo() {}
    assert_eq!(e.text(), std::fs::read_to_string(&path).unwrap());

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn keyboard_gate_blocks_typing_until_reenabled() {
    let mut editor = Editor::from_text("abc\n");
    editor.set_keyboard_enabled(false);
    let revision = editor.revision();
    assert!(!editor.handle(crate::Message::Key(crate::KeyInput::text("x"))));
    assert_eq!(editor.text(), "abc\n");
    assert_eq!(editor.revision(), revision);
    editor.set_keyboard_enabled(true);
    assert!(editor.handle(crate::Message::Key(crate::KeyInput::text("x"))));
    assert_eq!(editor.text(), "xabc\n");
}

#[test]
fn moving_the_cursor_does_not_change_the_revision() {
    let mut editor = Editor::from_text("abc\ndef\n");
    let revision = editor.revision();
    assert!(editor.handle(crate::Message::Click {
        line: 1,
        column: 2,
        extend: false,
    }));
    assert_eq!(editor.revision(), revision);
}

#[test]
fn lsp_position_uses_utf16_columns() {
    let mut editor = Editor::from_text("a😀b\n");
    editor.set_selection(crate::Selection::caret(crate::ByteOffset(5)));
    assert_eq!(editor.lsp_position(), (0, 3));
    editor.set_selection(crate::Selection::caret(crate::ByteOffset(6)));
    assert_eq!(editor.lsp_position(), (0, 4));
    editor.set_selection(crate::Selection::caret(crate::ByteOffset(7)));
    assert_eq!(editor.lsp_position(), (1, 0));
}

#[test]
fn word_wrap_index_maps_logical_lines_to_visual_rows() {
    let mut editor = Editor::from_text("abcdef\n\n");
    editor.set_viewport(10, 4);
    editor.set_word_wrap(true);
    assert_eq!(editor.wrap_width(), 4);
    assert_eq!(editor.visual_line_count(), 4);
    assert_eq!(editor.visual_row_for_line(0), 0);
    assert_eq!(editor.visual_row_for_line(1), 2);
    assert_eq!(editor.line_at_visual_row(1), (0, 1));
    assert_eq!(editor.line_at_visual_row(2), (1, 0));
    assert_eq!(editor.visible_segment_for_row(0, 0, 0, 5), "abcd");
    assert_eq!(editor.visible_segment_for_row(0, 1, 0, 5), "ef");
}

#[test]
fn disabling_word_wrap_restores_one_visual_row_per_logical_line() {
    let mut editor = Editor::from_text("abcdef\n");
    editor.set_viewport(10, 4);
    editor.set_word_wrap(true);
    assert_eq!(editor.visual_line_count(), 3);
    editor.set_word_wrap(false);
    assert_eq!(editor.visual_line_count(), 2);
    assert_eq!(editor.visual_row_for_line(0), 0);
}

#[test]
fn word_wrap_vertical_navigation_moves_between_visual_rows() {
    let mut editor = Editor::from_text("abcdefgh\n");
    editor.set_viewport(10, 4);
    editor.set_word_wrap(true);
    editor.set_selection(Selection::caret(ByteOffset(2)));
    assert!(key(&mut editor, Key::Down));
    assert_eq!(editor.selection().head, ByteOffset(6));
    assert_eq!(editor.cursor_position(), (0, 6));
}

#[test]
fn word_wrap_selection_is_split_per_visual_row() {
    let mut editor = Editor::from_text("abcdefgh\n");
    editor.set_viewport(10, 4);
    editor.set_word_wrap(true);
    editor.set_selection(Selection {
        anchor: ByteOffset(0),
        head: ByteOffset(8),
    });
    assert_eq!(editor.selection_columns_for_row(0, 0), Some((0, 4)));
    assert_eq!(editor.selection_columns_for_row(0, 1), Some((4, 8)));
    assert_eq!(editor.selection_columns_for_row(0, 2), None);
}

#[test]
fn word_wrap_breaks_on_spaces_instead_of_inside_words() {
    let mut editor = Editor::from_text("aaa bbb ccc\n");
    editor.set_viewport(10, 5);
    editor.set_word_wrap(true);
    assert_eq!(editor.visual_row_start(0, 0), 0);
    assert_eq!(editor.visual_row_start(0, 1), 4);
    assert_eq!(editor.visual_row_start(0, 2), 8);
    assert_eq!(editor.visual_row_end(0, 0), 4);
    assert_eq!(editor.visible_segment_for_row(0, 0, 0, 6), "aaa");
    assert_eq!(editor.visual_row_content_end(0, 0), 3);
}

/// Geometria di wrap completa esposta dalle API pubbliche, appiattita
/// in un vettore confrontabile: totale, mappa riga visuale -> (logica,
/// interna) e, per riga logica, partenza e triple
/// (inizio, fine, fine-contenuto) di ogni riga visuale.
fn wrap_geometry(editor: &Editor) -> Vec<u64> {
    let total = editor.visual_line_count();
    let mut geometry = vec![total];
    for row in 0..total {
        let (line, within) = editor.line_at_visual_row(row);
        geometry.push(line);
        geometry.push(within);
    }
    let lines = editor.line_count();
    for line in 0..lines {
        let first = editor.visual_row_for_line(line);
        geometry.push(first);
        let next = if line + 1 < lines {
            editor.visual_row_for_line(line + 1)
        } else {
            total
        };
        geometry.push(next - first);
        for row in first..next {
            let within = row - first;
            geometry.push(editor.visual_row_start(line, within));
            geometry.push(editor.visual_row_end(line, within));
            geometry.push(editor.visual_row_content_end(line, within));
        }
    }
    geometry
}

/// Oracolo: stessa geometria ricalcolata da zero su un editor nuovo
/// (subset `All` dell'indice), alla larghezza data.
fn fresh_wrap_geometry(text: &str, columns: usize) -> Vec<u64> {
    let mut editor = Editor::from_text(text);
    editor.set_viewport(10, columns);
    editor.set_word_wrap(true);
    wrap_geometry(&editor)
}

#[test]
fn wrap_incrementale_digitare_nel_mezzo_non_sposta_le_righe_sotto() {
    let mut text = String::new();
    for i in 0..5000 {
        text.push_str(if i == 2500 { "ab\n" } else { "abcdefgh\n" });
    }
    let mut editor = Editor::from_text(&text);
    editor.set_viewport(10, 4);
    editor.set_word_wrap(true);
    // 4999 righe da 2 visuali + la riga 2500 (1) + la riga vuota finale.
    assert_eq!(editor.visual_line_count(), 10_000);
    let below_before = editor.visual_row_for_line(2501);
    let at_before = editor.visual_row_for_line(2500);
    assert_eq!(at_before, 5000);
    // Caret dopo "ab" sulla riga 2500 (9 byte per riga prima).
    editor.set_selection(Selection::caret(at(2500 * 9 + 2)));
    typed(&mut editor, "cd");
    assert_eq!(editor.line_text(2500), "abcd");
    assert_eq!(editor.visual_row_for_line(2500), at_before);
    assert_eq!(editor.visual_row_for_line(2501), below_before);
    assert_eq!(editor.visual_line_count(), 10_000);
    assert_eq!(
        wrap_geometry(&editor),
        fresh_wrap_geometry(editor.text(), 4)
    );
}

#[test]
fn wrap_incrementale_inserisci_e_cancella_righe_sopra_sposta_sotto() {
    let mut editor = Editor::from_text("abcdefgh\nabcdefgh\nabcdefgh\n");
    editor.set_viewport(10, 4);
    editor.set_word_wrap(true);
    assert_eq!(editor.visual_row_for_line(1), 2);
    assert_eq!(editor.visual_line_count(), 7);
    // Due righe inserite in cima: 1 + 2 righe visuali.
    assert!(editor.insert("abcd\nabcdefgh\n"));
    assert_eq!(editor.visual_row_for_line(2), 3);
    assert_eq!(editor.visual_row_for_line(3), 5);
    assert_eq!(editor.visual_line_count(), 10);
    assert_eq!(
        wrap_geometry(&editor),
        fresh_wrap_geometry(editor.text(), 4)
    );
    // Le stesse due righe cancellate: tutto torna indietro di 3.
    editor.set_selection(Selection {
        anchor: at(0),
        head: at(14),
    });
    assert!(editor.insert(""));
    assert_eq!(editor.text(), "abcdefgh\nabcdefgh\nabcdefgh\n");
    assert_eq!(editor.visual_row_for_line(1), 2);
    assert_eq!(editor.visual_line_count(), 7);
    assert_eq!(
        wrap_geometry(&editor),
        fresh_wrap_geometry(editor.text(), 4)
    );
}

#[test]
fn wrap_incrementale_inserti_a_catena_senza_misure_intermedie() {
    let mut editor = Editor::from_text("riga uno lunga lunga\nseconda riga qui\nterza\n");
    editor.set_viewport(10, 6);
    editor.set_word_wrap(true);
    assert!(editor.visual_line_count() > editor.line_count());
    // Catena di insert diretti: nessun accesso di wrap tra un edit
    // e l'altro, gli intervalli sporchi si sovrappongono e si spostano.
    assert!(editor.insert("nuovo inizio\ncon wrapwrapwrap\n"));
    assert!(editor.insert("XYZ"));
    assert!(editor.insert("\nquota quota\n"));
    assert!(editor.insert("coda"));
    assert_eq!(
        wrap_geometry(&editor),
        fresh_wrap_geometry(editor.text(), 6)
    );
    // Cancellazione che attraversa più righe sporche/pulite.
    let start = editor.text().find("seconda").unwrap();
    let end = editor.text().find("terza").unwrap();
    editor.set_selection(Selection {
        anchor: at(start as u64),
        head: at(end as u64),
    });
    assert!(editor.insert(""));
    assert_eq!(
        wrap_geometry(&editor),
        fresh_wrap_geometry(editor.text(), 6)
    );
}

#[test]
fn wrap_incrementale_rientra_piu_righe_in_una_transazione() {
    let text = "abcdefghij\nklmnopqrst\nuvwxyz0123\n";
    let mut editor = Editor::from_text(text);
    editor.set_viewport(10, 6);
    editor.set_word_wrap(true);
    assert!(editor.visual_line_count() > 0);
    editor.set_selection(Selection {
        anchor: at(0),
        head: at(text.find("uvwxyz").unwrap() as u64 + 3),
    });
    assert!(key(&mut editor, Key::Tab));
    for (line, expected) in ["    abcdefghij", "    klmnopqrst", "    uvwxyz0123", ""]
        .iter()
        .enumerate()
    {
        assert_eq!(editor.line_text(line as u64), *expected);
    }
    assert_eq!(
        wrap_geometry(&editor),
        fresh_wrap_geometry(editor.text(), 6)
    );
    assert!(shift(&mut editor, Key::Tab));
    assert_eq!(
        wrap_geometry(&editor),
        fresh_wrap_geometry(editor.text(), 6)
    );
}

#[test]
fn wrap_incrementale_cambio_larghezza_ricalcola_tutto() {
    let mut editor = Editor::from_text("abcdefghij klmnop qrstuv\nxyz\n");
    editor.set_viewport(10, 4);
    editor.set_word_wrap(true);
    assert!(editor.visual_line_count() > 0);
    assert!(editor.insert("<<"));
    assert_eq!(
        wrap_geometry(&editor),
        fresh_wrap_geometry(editor.text(), 4)
    );
    editor.set_wrap_width(3);
    assert_eq!(
        wrap_geometry(&editor),
        fresh_wrap_geometry(editor.text(), 3)
    );
    editor.set_wrap_width(11);
    assert_eq!(
        wrap_geometry(&editor),
        fresh_wrap_geometry(editor.text(), 11)
    );
    editor.set_viewport(10, 4);
    assert_eq!(
        wrap_geometry(&editor),
        fresh_wrap_geometry(editor.text(), 4)
    );
}

#[test]
fn wrap_incrementale_undo_redo_ripristina_la_geometria() {
    let mut editor = Editor::from_text("abcdefgh\nabcdefgh\n");
    editor.set_viewport(10, 4);
    editor.set_word_wrap(true);
    let before = wrap_geometry(&editor);
    assert!(editor.insert("abcd\nabcdefghij\n"));
    let after = wrap_geometry(&editor);
    assert_ne!(before, after);
    assert_eq!(after, fresh_wrap_geometry(editor.text(), 4));
    assert!(editor.undo());
    assert_eq!(editor.text(), "abcdefgh\nabcdefgh\n");
    assert_eq!(wrap_geometry(&editor), before);
    assert!(editor.redo());
    assert_eq!(wrap_geometry(&editor), after);
}

#[test]
fn auto_chiusura_parentesi_e_virgolette() {
    let mut e = Editor::from_text("");
    typed(&mut e, "(");
    assert_eq!(e.text(), "()");
    assert_eq!(e.cursor(), at(1));
    typed(&mut e, "x");
    assert_eq!(e.text(), "(x)");
    typed(&mut e, ")");
    assert_eq!(e.text(), "(x)");
    assert_eq!(e.cursor(), at(3));

    let mut e = Editor::from_text("");
    typed(&mut e, "\"");
    assert_eq!(e.text(), "\"\"");
    // Il secondo apice chiude, non ne apre un altro.
    typed(&mut e, "\"");
    assert_eq!(e.text(), "\"\"");

    let mut e = Editor::from_text("");
    e.set_auto_close(false);
    typed(&mut e, "(");
    assert_eq!(e.text(), "(");
}

#[test]
fn auto_chiusura_avvolge_la_selezione() {
    let mut e = Editor::from_text("ciao");
    e.set_selection(Selection {
        anchor: at(0),
        head: at(4),
    });
    typed(&mut e, "[");
    assert_eq!(e.text(), "[ciao]");
}

#[test]
fn auto_rientro_su_invio() {
    let mut e = Editor::from_text("    ciao");
    key(&mut e, Key::End);
    key(&mut e, Key::Enter);
    assert_eq!(e.text(), "    ciao\n    ");
    e.set_auto_indent(false);
    key(&mut e, Key::Enter);
    assert_eq!(e.text(), "    ciao\n    \n");
}

#[test]
fn invio_dopo_apertura_aggiunge_un_livello() {
    for (text, expected) in [
        ("if (x) {", "if (x) {\n    "),
        ("    if {", "    if {\n        "),
        ("arr[", "arr[\n    "),
        ("foo(", "foo(\n    "),
        // Spazi dopo l'apertura non cambiano la regola.
        ("if {  ", "if {  \n    "),
    ] {
        let mut e = Editor::from_text(text);
        key(&mut e, Key::End);
        key(&mut e, Key::Enter);
        assert_eq!(e.text(), expected, "testo iniziale {text:?}");
    }
}

#[test]
fn invio_prima_di_chiusura_toglie_un_livello() {
    for (text, caret, expected) in [
        ("    }", 4, "    \n}"),
        ("        ]", 8, "        \n    ]"),
        ("    foo)", 7, "    foo\n)"),
        // Meno di un livello: il rientro della nuova riga si ferma a 0.
        ("  }", 2, "  \n}"),
    ] {
        let mut e = Editor::from_text(text);
        e.set_selection(Selection::caret(at(caret)));
        key(&mut e, Key::Enter);
        assert_eq!(e.text(), expected, "testo iniziale {text:?}");
    }
}

#[test]
fn invio_tra_coppia_apre_tre_righe() {
    for (text, caret, expected, middle) in [
        ("()", 1, "(\n    \n)", 6),
        ("[]", 1, "[\n    \n]", 6),
        ("{}", 1, "{\n    \n}", 6),
        ("    ()", 5, "    (\n        \n    )", 14),
    ] {
        let mut e = Editor::from_text(text);
        e.set_selection(Selection::caret(at(caret)));
        key(&mut e, Key::Enter);
        assert_eq!(e.text(), expected, "testo iniziale {text:?}");
        assert_eq!(e.cursor(), at(middle), "caret per {text:?}");
        assert_eq!(e.cursor_position().0, 1, "riga del caret per {text:?}");
    }
}

#[test]
fn invio_tra_coppie_su_piu_cursori() {
    let mut e = Editor::from_text("()\n()\n");
    e.set_selection(Selection::caret(at(1)));
    assert!(e.add_cursor_below());
    assert_eq!(e.selection_count(), 2);
    key(&mut e, Key::Enter);
    assert_eq!(e.text(), "(\n    \n)\n(\n    \n)\n");
    let mut heads: Vec<u64> = e
        .all_selections()
        .iter()
        .map(|selection| selection.head.0)
        .collect();
    heads.sort_unstable();
    assert_eq!(heads, [6, 15]);
    // Un solo passo di undo per l'Invio su entrambi i cursori.
    assert!(e.undo());
    assert_eq!(e.text(), "()\n()\n");
    assert_eq!(e.selection_count(), 2);
}

#[test]
fn invio_annidato_accumula_i_livelli() {
    let mut e = Editor::from_text("if {");
    key(&mut e, Key::End);
    key(&mut e, Key::Enter);
    assert_eq!(e.text(), "if {\n    ");
    assert!(e.insert("while ["));
    key(&mut e, Key::Enter);
    assert_eq!(e.text(), "if {\n    while [\n        ");
    assert!(e.insert("for ("));
    key(&mut e, Key::Enter);
    assert_eq!(e.text(), "if {\n    while [\n        for (\n            ");
}

#[test]
fn invio_in_modalita_tab_usa_tabulazioni() {
    let mut e = Editor::from_text("\tif {");
    e.set_use_tabs(true);
    key(&mut e, Key::End);
    key(&mut e, Key::Enter);
    assert_eq!(e.text(), "\tif {\n\t\t");

    let mut e = Editor::from_text("\t\t}");
    e.set_use_tabs(true);
    e.set_selection(Selection::caret(at(2)));
    key(&mut e, Key::Enter);
    assert_eq!(e.text(), "\t\t\n\t}");

    let mut e = Editor::from_text("()");
    e.set_use_tabs(true);
    e.set_selection(Selection::caret(at(1)));
    key(&mut e, Key::Enter);
    assert_eq!(e.text(), "(\n\t\n)");
    assert_eq!(e.cursor(), at(3));
}

#[test]
fn invio_auto_indentato_e_un_solo_passo_di_undo() {
    let mut e = Editor::from_text("if {");
    key(&mut e, Key::End);
    key(&mut e, Key::Enter);
    assert_eq!(e.text(), "if {\n    ");
    assert!(e.undo());
    assert_eq!(e.text(), "if {");
    assert_eq!(e.cursor(), at(4));
    assert!(!e.undo());

    let mut e = Editor::from_text("()");
    e.set_selection(Selection::caret(at(1)));
    key(&mut e, Key::Enter);
    assert_eq!(e.text(), "(\n    \n)");
    assert_eq!(e.cursor(), at(6));
    assert!(e.undo());
    assert_eq!(e.text(), "()");
    assert_eq!(e.cursor(), at(1));
    assert!(!e.undo());
    // Anche il redo riporta il caret sulla riga centrale.
    assert!(e.redo());
    assert_eq!(e.text(), "(\n    \n)");
    assert_eq!(e.cursor(), at(6));
}

#[test]
fn tab_usa_spazi_o_tabulazione_secondo_impostazione() {
    let mut e = Editor::from_text("");
    key(&mut e, Key::Tab);
    assert_eq!(e.text(), "    ");
    e.set_use_tabs(true);
    key(&mut e, Key::Tab);
    assert_eq!(e.text(), "    \t");
}

#[test]
fn select_next_occurrence_dalla_selezione_e_digita_su_tutte() {
    let mut e = Editor::from_text("foo foo foo");
    e.set_selection(Selection {
        anchor: at(0),
        head: at(3),
    });
    assert!(e.select_next_occurrence());
    assert_eq!(e.selection_count(), 2);
    assert!(e.select_next_occurrence());
    assert_eq!(e.selection_count(), 3);
    typed(&mut e, "x");
    assert_eq!(e.text(), "x x x");
    // Undo in un solo passo: testo e multi-cursore tornano com'erano.
    assert!(e.undo());
    assert_eq!(e.text(), "foo foo foo");
    assert_eq!(e.selection_count(), 3);
}

#[test]
fn select_next_occurrence_parte_dalla_parola_sotto_il_cursore() {
    let mut e = Editor::from_text("foo bar foo");
    e.set_selection(Selection::caret(at(5)));
    assert!(e.select_next_occurrence());
    assert_eq!(e.selected_text(), "bar");
    assert_eq!(e.selection_count(), 1);
    // Non ci sono altre occorrenze di "bar".
    assert!(!e.select_next_occurrence());
}

#[test]
fn select_all_occurrences_dalla_parola_sotto_il_cursore() {
    let mut e = Editor::from_text("foo bar foo foo");
    e.set_selection(Selection::caret(at(1)));
    assert!(e.select_all_occurrences());
    assert_eq!(e.selection_count(), 3);
    typed(&mut e, "z");
    assert_eq!(e.text(), "z bar z z");
    assert!(e.undo());
    assert_eq!(e.text(), "foo bar foo foo");
}

#[test]
fn cursori_sopra_sotto_e_cancellazione_su_tutti() {
    let mut e = Editor::from_text("abc\ndef\nghi");
    e.set_selection(Selection::caret(at(5)));
    assert!(e.add_cursor_above());
    assert_eq!(e.selection_count(), 2);
    assert_eq!(e.cursor(), at(1));
    typed(&mut e, "X");
    assert_eq!(e.text(), "aXbc\ndXef\nghi");
    assert!(e.undo());
    assert_eq!(e.text(), "abc\ndef\nghi");

    e.set_selection(Selection::caret(at(1)));
    assert!(e.add_cursor_below());
    assert!(e.add_cursor_below());
    assert_eq!(e.selection_count(), 3);
    key(&mut e, Key::Delete);
    assert_eq!(e.text(), "ac\ndf\ngi");
    // Esc (gestito dall'app) torna al cursore primario.
    assert!(e.clear_extra_selections());
    assert_eq!(e.selection_count(), 1);
}

#[test]
fn cursore_vertical_tronca_la_colonna_come_scintilla() {
    // Oracle `_add_cursor_vertical`: la colonna si tronca alla lunghezza
    // reale della riga e il cursore nuovo diventa il riferimento per il
    // passo successivo.
    let mut e = Editor::from_text("abcdef\nxy\nabcdef");
    e.set_selection(Selection::caret(at(4)));
    assert!(e.add_cursor_below());
    assert_eq!(
        e.cursor(),
        at(9),
        "riga corta: colonna troncata a fine riga"
    );
    assert!(e.add_cursor_below());
    assert_eq!(e.cursor(), at(12), "riferimento = cursore appena aggiunto");
    assert_eq!(e.selection_count(), 3);
    // Oltre l'ultima riga non aggiunge nulla.
    assert!(!e.add_cursor_below());
}

#[test]
fn su_e_giu_muovono_tutti_i_cursori() {
    let mut e = Editor::from_text("abc\ndef\nghi");
    e.set_selection(Selection::caret(at(1)));
    assert!(e.add_cursor_below());
    assert_eq!(e.selection_count(), 2);
    key(&mut e, Key::Down);
    let mut heads: Vec<u64> = e
        .all_selections()
        .iter()
        .map(|selection| selection.head.0)
        .collect();
    heads.sort_unstable();
    assert_eq!(heads, [5, 9]);
}

#[test]
fn numeri_incrementali_su_tutti_i_cursori_e_undo() {
    let mut e = Editor::from_text("a\nb\nc\n");
    e.set_selection(Selection::caret(at(0)));
    assert!(e.add_cursor_below());
    assert!(e.add_cursor_below());
    assert_eq!(e.selection_count(), 3);
    assert!(e.insert_incremental_numbers());
    // I cursori sono vuoti: i numeri si inseriscono davanti alla riga.
    assert_eq!(e.text(), "1a\n2b\n3c\n");
    assert_eq!(e.selection_count(), 1);
    assert!(e.undo());
    assert_eq!(e.text(), "a\nb\nc\n");
    assert_eq!(e.selection_count(), 3);
    // Con un solo cursore non fa nulla (come l'upstream).
    assert!(e.clear_extra_selections());
    assert!(!e.insert_incremental_numbers());
}

#[test]
fn tipografia_intelligente_sostituisce_trattini_e_puntini() {
    let mut e = Editor::from_text("");
    e.set_smart_typography(true);
    typed(&mut e, "--");
    assert_eq!(e.text(), "–");

    let mut e = Editor::from_text("");
    e.set_smart_typography(true);
    typed(&mut e, "---");
    assert_eq!(e.text(), "—");

    let mut e = Editor::from_text("");
    e.set_smart_typography(true);
    typed(&mut e, "...");
    assert_eq!(e.text(), "…");

    let mut e = Editor::from_text("");
    e.set_smart_typography(true);
    typed(&mut e, "\"ciao\"");
    assert_eq!(e.text(), "“ciao”");

    let mut e = Editor::from_text("");
    e.set_smart_typography(true);
    typed(&mut e, "l'uomo");
    assert_eq!(e.text(), "l’uomo");
}

#[test]
fn tipografia_intelligente_non_tocca_codice_e_latex() {
    // Blocco di codice Markdown (quattro spazi) e LaTeX: testo invariato.
    let mut e = Editor::from_text("    ");
    e.set_smart_typography(true);
    key(&mut e, Key::End);
    typed(&mut e, "--");
    assert_eq!(e.text(), "    --");

    let mut e = Editor::from_text("");
    e.set_highlight_mode(HighlightMode::Latex);
    e.set_smart_typography(true);
    typed(&mut e, "-- ...");
    assert_eq!(e.text(), "-- ...");
}

#[test]
fn paragrafo_del_cursore_si_ferma_alle_righe_vuote() {
    let mut e = Editor::from_text("a\nb\n\nc\nd\n");
    assert_eq!(e.paragraph_bounds(0), (0, 1));
    assert_eq!(e.paragraph_bounds(2), (2, 2));
    assert_eq!(e.paragraph_bounds(3), (3, 4));
    e.set_selection(Selection::caret(at(3)));
    assert_eq!(e.cursor_paragraph(), (0, 1));
}

#[test]
fn folding_per_rientri_e_ambienti_latex() {
    let mut e = Editor::from_text("a\n  b\n  c\nd\n\\begin{itemize}\n\\item x\n\\end{itemize}\n");
    let regions = e.fold_regions();
    assert!(regions.contains(&(0, 2)), "regioni: {regions:?}");
    assert!(regions.contains(&(4, 6)), "regioni: {regions:?}");
    assert!(!e.is_line_folded(0));
    assert_eq!(e.fold_all(), 2);
    assert!(e.is_line_folded(1));
    assert!(e.is_line_folded(5));
    e.unfold_all();
    assert_eq!(e.folded_count(), 0);
    assert!(!e.is_line_folded(1));
}

#[test]
fn margine_di_piegatura_marcatori_e_clic() {
    let mut e = Editor::from_text("a\n  b\n  c\nd\n\\begin{itemize}\n\\item x\n\\end{itemize}\n");
    assert_eq!(e.fold_markers(), vec![(0, false), (4, false)]);
    assert!(e.is_fold_header(0));
    assert!(e.is_fold_header(4));
    assert!(!e.is_fold_header(1));

    // Il clic sul margine arriva come messaggio del widget.
    assert!(e.handle(Message::ToggleFold { line: 0 }));
    assert!(e.is_line_folded(1) && e.is_line_folded(2));
    assert_eq!(e.fold_markers(), vec![(0, true), (4, false)]);
    assert!(e.handle(Message::ToggleFold { line: 0 }));
    assert!(!e.is_line_folded(1));

    // Una riga che non apre una regione non cambia nulla.
    assert!(!e.handle(Message::ToggleFold { line: 2 }));
    assert_eq!(e.folded_count(), 0);

    // Visibilità e geometria del margine.
    assert!(e.show_fold_margin());
    assert_eq!(e.fold_margin_width(), e.metrics().char_width);
    assert!(e.gutter_width() > e.fold_margin_left());
    e.set_show_fold_margin(false);
    assert_eq!(e.fold_margin_width(), 0.0);
    assert_eq!(e.fold_margin_left(), 0.0);
}

#[test]
fn spazi_e_tab_visibili_come_marcatori() {
    let mut editor = Editor::from_text("a b\tc\n");
    assert_eq!(editor.visible_segment(0, 0, 12), "a b c");
    editor.set_show_whitespace(true);
    assert_eq!(editor.visible_segment(0, 0, 12), "a·b→c");
    // Parzialmente visibile: la tab mantiene la larghezza delle colonne.
    assert_eq!(editor.visible_segment(0, 2, 6), "b→c");
    editor.set_show_whitespace(false);
    assert_eq!(editor.visible_segment(0, 0, 12), "a b c");
}

#[test]
fn eol_e_git_flags_sono_indipendenti() {
    let mut editor = Editor::from_text("uno\ndue\n");
    assert!(!editor.show_eol());
    editor.set_show_eol(true);
    assert!(editor.show_eol());
    let mut marks = crate::GitMarks::default();
    marks.added.insert(0);
    marks.modified.insert(1);
    editor.set_git_marks(marks);
    assert_eq!(editor.git_marks().kind(0), Some(crate::GitMarkKind::Added));
    assert_eq!(
        editor.git_marks().kind(1),
        Some(crate::GitMarkKind::Modified)
    );
    assert_eq!(editor.git_marks().kind(2), None);
    let mut blame = std::collections::BTreeMap::new();
    blame.insert(1, "Ada".to_string());
    editor.set_git_blame(blame);
    assert_eq!(editor.blame_author(1), Some("Ada"));
    assert_eq!(editor.blame_author(0), None);
}

#[test]
fn typewriter_mantiene_la_riga_al_centro() {
    let text: String = (0..100).map(|i| format!("riga {i}\n")).collect();
    let mut editor = Editor::from_text(&text);
    editor.set_viewport(10, 80);
    editor.set_selection(Selection::caret(at(text.find("riga 60").unwrap() as u64)));
    editor.set_typewriter_mode(true);
    // 10 righe visibili: la riga 60 deve stare intorno alla quinta.
    let top = editor.top_line();
    assert!((55..=60).contains(&top), "top={top}");
    // Muovendosi in fondo il centro resta valido senza superare il massimo.
    editor.set_selection(Selection::caret(at((text.len() - 1) as u64)));
    editor.ensure_cursor_visible();
    assert_eq!(editor.top_line(), editor.line_count() - 10);
}

#[test]
fn zoom_rotella_modifica_le_metriche_con_clamp() {
    let mut e = Editor::from_text("ab\n");
    let base = e.metrics().font_size;
    assert!(e.handle(Message::Zoom(2)));
    assert_eq!(e.metrics().font_size, base + 2.0);
    assert_eq!(
        e.metrics().row_height,
        ((base + 2.0) * 4.0 / 3.0 * 1.3).floor().max(12.0)
    );
    assert_eq!(e.metrics().char_width, e.metrics().pixel_size() * 0.6);
    assert!(e.handle(Message::Zoom(1000)));
    assert_eq!(e.metrics().font_size, 96.0);
    assert!(!e.handle(Message::Zoom(10)), "al clamp non cambia nulla");
    assert!(e.handle(Message::Zoom(-1000)));
    assert_eq!(e.metrics().font_size, 6.0);
}

#[test]
fn wrap_cell_at_somma_lo_start_della_riga_visuale() {
    let mut e = Editor::from_text("abcdefgh\n");
    e.set_viewport(10, 4);
    e.set_word_wrap(true);
    // Click sulla seconda riga visuale (start 4), una cella dal bordo.
    let x = e.text_origin_x() + e.metrics().char_width;
    let y = e.metrics().row_height * 1.5;
    assert_eq!(e.cell_at(x, y), (0, 5));
    // Prima riga visuale invariata.
    assert_eq!(e.cell_at(x, e.metrics().row_height * 0.5), (0, 1));
}

#[test]
fn wrap_row_geometry_matches_full_line_scan() {
    let text = "abc defghij\tklmnop\tqrstuvwxyz 日本 abcdefghijklmnop";
    let mut editor = Editor::from_text(text);
    editor.set_viewport(10, 6);
    editor.set_word_wrap(true);
    let line = editor.line_text(0).to_string();
    let tab = editor.metrics().tab_width.max(1);
    let total = editor.line_at_visual_row(editor.visual_line_count() - 1).0;
    assert_eq!(total, 0, "una sola riga logica");
    let rows = editor.visual_line_count();
    assert!(rows > 2, "la riga deve occupare più righe visuali: {rows}");
    let advance = |column: usize, c: char| {
        if c == '\t' {
            (column / tab + 1) * tab
        } else {
            column + if c >= '\u{2e80}' { 2 } else { 1 }
        }
    };
    let total_columns = line.chars().fold(0, &advance);
    assert_eq!(editor.line_content_columns(0), total_columns as u64);
    for row in 0..rows {
        let start = editor.visual_row_start(0, row) as usize;
        let end = editor.visual_row_end(0, row) as usize;
        let mut expected = start;
        let mut column = 0usize;
        for c in line.chars() {
            let next = advance(column, c);
            if next > end {
                break;
            }
            if !c.is_whitespace() {
                expected = next;
            }
            column = next;
        }
        let expected = expected.max(start) as u64;
        assert_eq!(
            editor.visual_row_content_end(0, row),
            expected,
            "riga {row}"
        );
        let columns = expected.saturating_sub(start as u64) as usize;
        assert_eq!(
            editor.visible_segment_for_row(0, row, 0, columns),
            editor.visible_segment(0, start, columns),
            "segmento riga {row}"
        );
        assert_eq!(
            editor.styled_runs_for_row(0, row, start, columns, &[]),
            editor.styled_runs(0, start, columns, &[]),
            "tratti riga {row}"
        );
    }
}

#[test]
fn wrap_nessuno_scroll_orizzontale() {
    let mut e = Editor::from_text(&"x".repeat(300));
    e.set_viewport(10, 80);
    e.set_word_wrap(true);
    key(&mut e, Key::End);
    assert_eq!(e.left_column(), 0, "in wrap left_column resta 0");
    assert_eq!(e.cursor_position(), (0, 300));
}
#[test]
fn vim_normal_insert_visual_e_operatori() {
    let mut e = Editor::from_text("uno due tre\nquattro cinque\n");
    e.set_vim_mode(true);
    let press = |e: &mut Editor, c: &str| {
        e.handle(Message::Key(KeyInput::text(c.to_string())));
    };
    let press_key = |e: &mut Editor, key: Key| {
        e.handle(Message::Key(KeyInput::new(key)));
    };
    // All'avvio: Normal. `l` avanza di un carattere, `w` alla parola dopo.
    press(&mut e, "l");
    assert_eq!(e.cursor_position(), (0, 1));
    press(&mut e, "w");
    assert_eq!(e.cursor_position(), (0, 4));
    press(&mut e, "b");
    assert_eq!(e.cursor_position(), (0, 0));
    // dw cancella "uno " (fino alla prossima parola).
    press(&mut e, "d");
    press(&mut e, "w");
    assert_eq!(e.text(), "due tre\nquattro cinque\n");
    // i -> Insert: digitazione normale; Esc -> Normal.
    press(&mut e, "i");
    press(&mut e, "X");
    assert_eq!(e.text(), "Xdue tre\nquattro cinque\n");
    press_key(&mut e, Key::Escape);
    // x cancella il carattere sotto il cursore (dopo Esc il cursore
    // e' appena dopo la X inserita, sulla 'd').
    press(&mut e, "x");
    assert_eq!(e.text(), "Xue tre\nquattro cinque\n");
    // dd: via l'intera riga corrente.
    press(&mut e, "d");
    press(&mut e, "d");
    assert_eq!(e.text(), "quattro cinque\n");
    // yy + p: incolla la riga sotto.
    press(&mut e, "y");
    press(&mut e, "y");
    press(&mut e, "p");
    assert_eq!(e.text(), "quattro cinque\nquattro cinque\n");
    // Visual: v + due `l` seleziona 3 caratteri, d li cancella.
    // (Il cursore dopo `p` e' all'inizio della riga incollata.)
    press(&mut e, "v");
    press(&mut e, "l");
    press(&mut e, "l");
    press(&mut e, "d");
    assert_eq!(e.text(), "quattro cinque\nattro cinque\n");
    // G va all'ultima riga; gg alla prima.
    press(&mut e, "G");
    assert_eq!(e.cursor_position(), (1, 0));
    press(&mut e, "g");
    press(&mut e, "g");
    assert_eq!(e.cursor_position(), (0, 0));
    // u annulla l'ultima operazione.
    press(&mut e, "u");
    assert_eq!(e.text(), "quattro cinque\nquattro cinque\n");
}

#[test]
fn vim_counts_and_colon_commands() {
    let mut e = Editor::from_text("a\nb\nc\nd\ne\nf\n");
    e.set_vim_mode(true);
    let press = |e: &mut Editor, c: &str| {
        e.handle(Message::Key(KeyInput::text(c.to_string())));
    };
    let enter = |e: &mut Editor| {
        e.handle(Message::Key(KeyInput::new(Key::Enter)));
    };

    // `5G` va alla riga 5 (indice 4), `gg` torna alla prima.
    press(&mut e, "5");
    press(&mut e, "G");
    assert_eq!(e.cursor_position(), (4, 0));
    press(&mut e, "g");
    press(&mut e, "g");
    assert_eq!(e.cursor_position(), (0, 0));

    // `3j` scende di tre righe; `2dd` elimina due righe.
    press(&mut e, "3");
    press(&mut e, "j");
    assert_eq!(e.cursor_position(), (3, 0));
    press(&mut e, "2");
    press(&mut e, "d");
    press(&mut e, "d");
    assert_eq!(e.text(), "a\nb\nc\nf\n");
    assert_eq!(e.cursor_position(), (3, 0));

    // `2x` cancella due caratteri (anche il newline finale).
    press(&mut e, "2");
    press(&mut e, "x");
    assert_eq!(e.text(), "a\nb\nc\n");

    // `:1` va alla prima riga, `:s/a/A/` sostituisce sulla riga corrente.
    press(&mut e, ":");
    press(&mut e, "1");
    enter(&mut e);
    assert_eq!(e.cursor_position(), (0, 0));
    for part in [":", "s", "/", "a", "/", "A", "/"] {
        press(&mut e, part);
    }
    enter(&mut e);
    assert_eq!(e.text(), "A\nb\nc\n");

    // `:%s/b/B/g` su tutto il documento.
    for part in [":", "%", "s", "/", "b", "/", "B", "/", "g"] {
        press(&mut e, part);
    }
    enter(&mut e);
    assert_eq!(e.text(), "A\nB\nc\n");

    // `:9` oltre l'ultima riga si ferma in fondo; `:noh` è innocuo.
    press(&mut e, ":");
    press(&mut e, "9");
    enter(&mut e);
    assert_eq!(e.cursor_position(), (2, 0));
    for part in [":", "n", "o", "h"] {
        press(&mut e, part);
    }
    enter(&mut e);
    assert_eq!(e.vim_label(), "NORMAL");
    assert_eq!(e.text(), "A\nB\nc\n");
}

#[test]
fn vim_disabled_ritorna_al_comportamento_normale() {
    let mut e = Editor::from_text("abc\n");
    e.set_vim_mode(true);
    e.set_vim_mode(false);
    // Senza Vim, `i` e `d` sono testo come sempre...
    // (in Insert di default dopo il disable: il motore non intercetta).
    assert!(e.handle(Message::Key(KeyInput::text("i".to_string()))));
    assert_eq!(e.text(), "iabc\n");
}

#[test]
fn doppio_click_seleziona_la_parola_intera() {
    let mut e = Editor::from_text("ciao mondo");
    // Prima pressione e seconda (doppio-click) su 'n' di "mondo".
    e.handle(Message::Click {
        line: 0,
        column: 7,
        extend: false,
    });
    assert_eq!(e.cursor(), at(7));
    assert!(e.handle(Message::SelectWord { line: 0, column: 7 }));
    assert_eq!(e.selected_text(), "mondo");
    assert_eq!(
        e.selection(),
        Selection {
            anchor: at(5),
            head: at(10)
        }
    );
    assert_eq!(e.selection_count(), 1);
}

#[test]
fn triplo_click_seleziona_la_frase_e_quadruplo_il_paragrafo() {
    let mut e = Editor::from_text(
        "Prima frase qui. La seconda frase\ncontinua qui! Terza frase del paragrafo.\n\nAltro paragrafo.\n",
    );
    // Triplo click sulla seconda frase (oltre l'a-capo).
    e.handle(Message::SelectSentence { line: 1, column: 2 });
    assert_eq!(e.selected_text(), "La seconda frase\ncontinua qui!");
    // Triplo click sulla prima frase.
    e.handle(Message::SelectSentence { line: 0, column: 3 });
    assert_eq!(e.selected_text(), "Prima frase qui.");
    // Quadruplo click: tutto il paragrafo corrente, non l'altro.
    e.handle(Message::SelectParagraph { line: 1, column: 5 });
    assert_eq!(
        e.selected_text(),
        "Prima frase qui. La seconda frase\ncontinua qui! Terza frase del paragrafo."
    );
    // Il punto decimale non chiude la frase.
    let mut e = Editor::from_text("Il valore è 1.5 volte. Fine.");
    e.handle(Message::SelectSentence {
        line: 0,
        column: 20,
    });
    assert_eq!(e.selected_text(), "Il valore è 1.5 volte.");
    // In tabella la "frase" è la riga, chiusa da \\.
    let mut e = Editor::from_text("\\begin{tabular}{cc}\na & b \\\\\nc & d \\\\\n\\end{tabular}\n");
    e.handle(Message::SelectSentence { line: 1, column: 2 });
    assert_eq!(e.selected_text(), "a & b \\\\");
    e.handle(Message::SelectSentence { line: 2, column: 2 });
    assert_eq!(e.selected_text(), "c & d \\\\");
}

#[test]
fn doppio_click_su_spazio_mette_il_caret() {
    let mut e = Editor::from_text("ciao mondo");
    e.handle(Message::Click {
        line: 0,
        column: 0,
        extend: false,
    });
    assert!(e.handle(Message::SelectWord { line: 0, column: 4 }));
    assert_eq!(e.selection(), Selection::caret(at(4)));
    assert_eq!(e.selected_text(), "");
    assert_eq!(e.selection_count(), 1);
}

#[test]
fn doppio_click_a_fine_testo_e_con_caratteri_multibyte() {
    // A fine testo/linea, senza carattere in offset: vale la parola che
    // finisce lì (come il click sulla seconda metà dell'ultimo carattere).
    let mut e = Editor::from_text("ciao mondo");
    assert!(e.handle(Message::SelectWord {
        line: 0,
        column: 10
    }));
    assert_eq!(e.selected_text(), "mondo");

    // Espansione su caratteri multibyte e `_`/cifre: byte corretti.
    let mut e = Editor::from_text("mòndo foo_bar42");
    assert!(e.handle(Message::SelectWord { line: 0, column: 2 })); // 'n' di "mòndo"
    assert_eq!(e.selected_text(), "mòndo");
    assert_eq!(
        e.selection(),
        Selection {
            anchor: at(0),
            head: at(6)
        }
    );
    assert!(e.handle(Message::SelectWord {
        line: 0,
        column: 10
    })); // 'b' di "foo_bar42"
    assert_eq!(e.selected_text(), "foo_bar42");
    assert_eq!(
        e.selection(),
        Selection {
            anchor: at(7),
            head: at(16)
        }
    );
}

#[test]
fn ctrl_freccia_salta_ai_confini_di_parola() {
    // "foo bar_baz  qux!": avanti salta separatori e parola (fine
    // parola), indietro salta separatori e parola (inizio parola).
    let mut e = Editor::from_text("foo bar_baz  qux!");
    assert!(ctrl_key(&mut e, Key::Right));
    assert_eq!(e.cursor(), at(3));
    assert!(ctrl_key(&mut e, Key::Right));
    assert_eq!(e.cursor(), at(11));
    assert!(ctrl_key(&mut e, Key::Right));
    assert_eq!(e.cursor(), at(16));
    assert!(ctrl_key(&mut e, Key::Right));
    assert_eq!(e.cursor(), at(17));
    assert!(!ctrl_key(&mut e, Key::Right));
    assert!(ctrl_key(&mut e, Key::Left));
    assert_eq!(e.cursor(), at(13));
    assert!(ctrl_key(&mut e, Key::Left));
    assert_eq!(e.cursor(), at(4));
    assert!(ctrl_key(&mut e, Key::Left));
    assert_eq!(e.cursor(), at(0));
    assert!(!ctrl_key(&mut e, Key::Left));
    // Da dentro una parola: inizio/fine della stessa.
    e.set_selection(Selection::caret(at(6)));
    assert!(ctrl_key(&mut e, Key::Left));
    assert_eq!(e.cursor(), at(4));
    assert!(ctrl_key(&mut e, Key::Right));
    assert_eq!(e.cursor(), at(11));
    // Parole Unicode: `ò` è alfanumerico (2 byte).
    let mut e = Editor::from_text("mòndo foo");
    e.set_selection(Selection::caret(at(6)));
    assert!(ctrl_key(&mut e, Key::Left));
    assert_eq!(e.cursor(), at(0));
}

#[test]
fn ctrl_shift_freccia_estende_ai_confini_di_parola() {
    let mut e = Editor::from_text("foo bar_baz  qux");
    assert!(ctrl_shift_key(&mut e, Key::Right));
    assert_eq!(e.selected_text(), "foo");
    assert!(ctrl_shift_key(&mut e, Key::Right));
    assert_eq!(e.selected_text(), "foo bar_baz");
    assert!(ctrl_shift_key(&mut e, Key::Left));
    assert_eq!(
        e.selection(),
        Selection {
            anchor: at(0),
            head: at(4)
        }
    );
    assert_eq!(e.selected_text(), "foo ");
}

#[test]
fn ctrl_su_giu_conserva_la_colonna_come_le_frecce() {
    let mut e = Editor::from_text("abcdef\nxy\nàèìòùz");
    key(&mut e, Key::End); // colonna 6
    assert!(ctrl_key(&mut e, Key::Down));
    assert_eq!(e.cursor_position(), (1, 2));
    assert!(ctrl_key(&mut e, Key::Down));
    assert_eq!(e.cursor_position(), (2, 6));
    assert!(ctrl_key(&mut e, Key::Up));
    assert!(ctrl_key(&mut e, Key::Up));
    assert_eq!(e.cursor(), at(6));
}

#[test]
fn ctrl_freccia_muove_tutti_i_cursori() {
    let mut e = Editor::from_text("aa bb\ncc dd\n");
    e.set_selection(Selection::caret(at(1)));
    assert!(e.add_cursor_below());
    assert!(ctrl_key(&mut e, Key::Right));
    let mut heads: Vec<u64> = e
        .all_selections()
        .iter()
        .map(|selection| selection.head.0)
        .collect();
    heads.sort_unstable();
    assert_eq!(heads, [2, 8]);
}

#[test]
fn ctrl_backspace_e_delete_cancellano_per_parola() {
    let mut e = Editor::from_text("foo bar baz");
    key(&mut e, Key::End);
    assert!(ctrl_key(&mut e, Key::Backspace));
    assert_eq!(e.text(), "foo bar ");
    assert_eq!(e.cursor(), at(8));
    // Salta lo spazio e cancella "bar ".
    assert!(ctrl_key(&mut e, Key::Backspace));
    assert_eq!(e.text(), "foo ");
    assert_eq!(e.cursor(), at(4));

    let mut e = Editor::from_text("foo bar baz");
    assert!(ctrl_key(&mut e, Key::Delete));
    assert_eq!(e.text(), " bar baz");
    assert_eq!(e.cursor(), at(0));
    assert!(ctrl_key(&mut e, Key::Delete));
    assert_eq!(e.text(), " baz");

    // Con selezione: cancella la selezione, non la parola.
    let mut e = Editor::from_text("foo bar baz");
    e.set_selection(Selection {
        anchor: at(4),
        head: at(7),
    });
    assert!(ctrl_key(&mut e, Key::Delete));
    assert_eq!(e.text(), "foo  baz");
    assert_eq!(e.cursor(), at(4));
    // Da qui Ctrl+Backspace salta lo spazio prima del cursore e
    // cancella "foo " (resta il secondo spazio).
    assert!(ctrl_key(&mut e, Key::Backspace));
    assert_eq!(e.text(), " baz");
    assert_eq!(e.cursor(), at(0));
}

#[test]
fn shift_tab_dedenta_le_righe_selezionate() {
    let mut e = Editor::from_text("    foo\n\tbar\n  baz\nqux");
    // Selezione 0..19: copre le righe 0-2 (19 è l'inizio della riga 3).
    e.set_selection(Selection {
        anchor: at(0),
        head: at(19),
    });
    assert!(shift(&mut e, Key::Tab));
    assert_eq!(e.text(), "foo\nbar\nbaz\nqux");
    assert_eq!(e.selected_text(), "foo\nbar\nbaz\n");
    assert_eq!(e.cursor(), at(12));
    // Undo in un solo passo ripristina rientri e selezione.
    assert!(e.undo());
    assert_eq!(e.text(), "    foo\n\tbar\n  baz\nqux");

    // Senza selezione: riga corrente.
    let mut e = Editor::from_text("    foo\nbar");
    e.set_selection(Selection::caret(at(6)));
    assert!(shift(&mut e, Key::Tab));
    assert_eq!(e.text(), "foo\nbar");
    assert_eq!(e.cursor(), at(2));

    // Nessun rientro da togliere: nulla cambia.
    let mut e = Editor::from_text("foo");
    e.set_selection(Selection::caret(at(1)));
    assert!(!shift(&mut e, Key::Tab));
    assert_eq!(e.text(), "foo");
}

#[test]
fn tab_rientra_le_righe_di_una_selezione_multiriga() {
    let mut e = Editor::from_text("foo\nbar\nbaz");
    e.set_selection(Selection {
        anchor: at(0),
        head: at(7),
    });
    assert!(key(&mut e, Key::Tab));
    assert_eq!(e.text(), "    foo\n    bar\nbaz");
    // L'ancora a inizio riga si sposta dopo il rientro inserito.
    assert_eq!(e.selected_text(), "foo\n    bar");
    // Un solo passo di undo per tutte le righe.
    assert!(e.undo());
    assert_eq!(e.text(), "foo\nbar\nbaz");
    assert_eq!(e.selected_text(), "foo\nbar");

    // Con le tabulazioni il rientro è un `\t` per riga.
    let mut e = Editor::from_text("foo\nbar\n");
    e.set_use_tabs(true);
    e.set_selection(Selection {
        anchor: at(0),
        head: at(8),
    });
    assert!(key(&mut e, Key::Tab));
    assert_eq!(e.text(), "\tfoo\n\tbar\n");

    // Selezione su una sola riga: Tab sostituisce come prima.
    let mut e = Editor::from_text("foo bar");
    e.set_selection(Selection {
        anchor: at(0),
        head: at(3),
    });
    assert!(key(&mut e, Key::Tab));
    assert_eq!(e.text(), "     bar");
    assert_eq!(e.cursor(), at(4));
}

#[test]
fn tab_rientra_le_righe_con_piu_cursori() {
    let mut e = Editor::from_text("a\nb\nc");
    e.set_selection(Selection::caret(at(0)));
    assert!(e.add_cursor_below());
    assert!(e.add_cursor_below());
    assert_eq!(e.selection_count(), 3);
    assert!(key(&mut e, Key::Tab));
    assert_eq!(e.text(), "    a\n    b\n    c");
    assert!(e.undo());
    assert_eq!(e.text(), "a\nb\nc");
    assert_eq!(e.selection_count(), 3);
}

#[test]
fn escape_riporta_al_solo_cursore_primario() {
    let mut e = Editor::from_text("abc\ndef\nghi");
    e.set_selection(Selection::caret(at(1)));
    assert!(e.add_cursor_below());
    assert!(e.add_cursor_below());
    assert_eq!(e.selection_count(), 3);
    // Esc consumato: restano solo primario (l'ultimo aggiunto, by
    // add_cursor_below è primario il più in basso: offset 9).
    assert!(key(&mut e, Key::Escape));
    assert_eq!(e.selection_count(), 1);
    assert_eq!(e.cursor(), at(9));
    // Senza extra: Esc torna alla shell.
    assert!(!key(&mut e, Key::Escape));
}

#[test]
fn insert_alterna_overwrite_e_sostituisce_il_carattere() {
    let mut e = Editor::from_text("abc");
    assert!(!e.insert_mode());
    assert!(key(&mut e, Key::Insert));
    assert!(e.insert_mode());
    typed(&mut e, "X");
    assert_eq!(e.text(), "Xbc");
    assert_eq!(e.cursor(), at(1));
    typed(&mut e, "Y");
    assert_eq!(e.text(), "XYc");
    assert!(key(&mut e, Key::Insert));
    assert!(!e.insert_mode());
    typed(&mut e, "Z");
    assert_eq!(e.text(), "XYZc");
    assert_eq!(e.cursor(), at(3));

    // Con selezione non vuota: sostituzione ordinaria.
    let mut e = Editor::from_text("abc");
    e.set_selection(Selection {
        anchor: at(1),
        head: at(2),
    });
    assert!(key(&mut e, Key::Insert));
    typed(&mut e, "X");
    assert_eq!(e.text(), "aXc");
    assert_eq!(e.cursor(), at(2));

    // A fine riga/testo e sul terminatore inserisce, non mangia.
    let mut e = Editor::from_text("ab\ncd");
    assert!(key(&mut e, Key::Insert));
    e.set_selection(Selection::caret(at(2)));
    typed(&mut e, "X");
    assert_eq!(e.text(), "abX\ncd");
    e.set_selection(Selection::caret(at(6)));
    typed(&mut e, "Y");
    assert_eq!(e.text(), "abX\ncdY");
}

#[test]
fn ctrl_shift_z_non_rifà_piu() {
    let mut e = Editor::from_text("x");
    key(&mut e, Key::End);
    typed(&mut e, "àb");
    assert!(ctrl(&mut e, "z"));
    assert_eq!(e.text(), "x");
    // Ctrl+Shift+Z: non gestito (né redo né undo).
    assert!(!e.handle(Message::Key(KeyInput::text("Z").ctrl().shift())));
    assert_eq!(e.text(), "x");
    // Il redo resta Ctrl+Y.
    assert!(ctrl(&mut e, "y"));
    assert_eq!(e.text(), "xàb");
}

/// Typing at the bottom (and the top) of a 10k-line document goes
/// through the incremental `refresh_from` splice: the snapshot text,
/// line starts, line texts and cursor must stay exact.
#[test]
fn typing_at_end_of_large_document_stays_correct() {
    let mut model: String = (0..10_000).map(|index| format!("row{index}\n")).collect();
    model.pop(); // last line without terminator
    let mut e = Editor::from_text(&model);
    assert_eq!(e.line_count(), 10_000);
    assert_eq!(e.line_text(0), "row0");
    assert_eq!(e.line_text(9_999), "row9999");

    // Type at the very end.
    e.set_selection(Selection::caret(at(model.len() as u64)));
    assert!(e.insert("!tail"));
    model.push_str("!tail");
    assert_eq!(e.text(), model);
    assert_eq!(e.line_count(), 10_000);
    assert_eq!(e.line_text(9_999), "row9999!tail");
    assert_eq!(e.line_text(0), "row0");
    assert_eq!(e.cursor_position(), (9_999, "row9999!tail".len() as u64));
    assert_eq!(e.cursor(), at(model.len() as u64));

    // Append whole new lines at the end in one insert.
    assert!(e.insert("\nnew1\nnew2"));
    model.push_str("\nnew1\nnew2");
    assert_eq!(e.text(), model);
    assert_eq!(e.line_count(), 10_002);
    assert_eq!(e.line_text(9_999), "row9999!tail");
    assert_eq!(e.line_text(10_000), "new1");
    assert_eq!(e.line_text(10_001), "new2");
    assert_eq!(e.cursor_position(), (10_001, 4));

    // Type at the very top: every later line start shifts.
    e.set_selection(Selection::caret(at(0)));
    assert!(e.insert("top\n"));
    model.insert_str(0, "top\n");
    assert_eq!(e.text(), model);
    assert_eq!(e.line_count(), 10_003);
    assert_eq!(e.line_text(0), "top");
    assert_eq!(e.line_text(1), "row0");
    assert_eq!(e.line_text(10_002), "new2");
    assert_eq!(e.cursor_position(), (1, 0));

    // Delete at the top, merging the first two lines back.
    e.set_selection(Selection {
        anchor: at(0),
        head: at(4),
    });
    assert!(e.insert(""));
    model.replace_range(0..4, "");
    assert_eq!(e.text(), model);
    assert_eq!(e.line_count(), 10_002);
    assert_eq!(e.line_text(0), "row0");

    // Backspace at the end and text after a multi-line paste at the
    // top keep the tail line starts aligned afterwards.
    e.set_selection(Selection::caret(at(model.len() as u64)));
    assert!(key(&mut e, Key::Backspace));
    model.pop();
    assert_eq!(e.text(), model);
    assert_eq!(e.line_text(10_001), "new");
    assert_eq!(e.cursor_position().0, 10_001);

    // Undo/redo take the full-refresh path and must still agree.
    assert!(e.undo());
    model.push('2');
    assert_eq!(e.text(), model);
    assert_eq!(e.line_text(10_001), "new2");
    assert!(e.redo());
    model.pop();
    assert_eq!(e.text(), model);
    assert_eq!(e.line_text(10_001), "new");
}

/// Le guide di indentazione stanno ai multipli della larghezza del tab,
/// anche sulle righe vuote in mezzo a un blocco.
#[test]
fn indent_guides_follow_the_indentation() {
    let e = Editor::from_text("a\n        b\n\n        c\n\td\ne\n");
    assert!(e.indent_guides(0).is_empty());
    assert_eq!(e.indent_guides(1), [4]);
    assert_eq!(e.indent_guides(2), [4]);
    assert!(e.indent_guides(4).is_empty());
    assert!(e.indent_guides(5).is_empty());
}

/// La dimensione è in punti, come nell'upstream: 11 pt sono 14,7 px a 96 dpi
/// e l'interlinea è di circa 19 px.
#[test]
fn point_size_drives_pixel_metrics() {
    let mut metrics = Editor::from_text("").metrics().clone();
    metrics.set_point_size(11.0);
    assert_eq!(metrics.font_size, 11.0);
    assert!((metrics.pixel_size() - 14.666).abs() < 0.01);
    assert_eq!(metrics.row_height, 19.0);
    assert!((metrics.char_width - 8.8).abs() < 0.01);
}

#[test]
fn word_under_cursor_highlights_whole_occurrences_only() {
    let mut editor = Editor::from_text("uno unoxx uno_2 uno\n");
    let caret = |editor: &mut Editor, at: u64| {
        editor.set_selection(Selection::caret(ByteOffset(at)));
        editor.update_word_highlights(true);
        editor.word_highlights().to_vec()
    };
    assert_eq!(caret(&mut editor, 1), [(0, 3), (16, 19)]);
    // Sul bordo della parola, con la selezione o da spenta: niente.
    assert!(caret(&mut editor, 0).is_empty());
    assert!(caret(&mut editor, 3).is_empty());
    editor.set_selection(Selection {
        anchor: ByteOffset(0),
        head: ByteOffset(2),
    });
    editor.update_word_highlights(true);
    assert!(editor.word_highlights().is_empty());
    editor.set_selection(Selection::caret(ByteOffset(1)));
    editor.update_word_highlights(false);
    assert!(editor.word_highlights().is_empty());
}

fn drag_rectangle(editor: &mut Editor, from: (u64, u64), to: (u64, u64)) {
    editor.handle(Message::RectStart {
        line: from.0,
        column: from.1,
        extend: false,
    });
    editor.handle(Message::RectDrag {
        line: to.0,
        column: to.1,
    });
}

#[test]
fn alt_drag_selects_a_rectangle_and_types_on_every_line() {
    let mut editor = Editor::from_text("abcdef\nxy\nmnopqr\n");
    drag_rectangle(&mut editor, (0, 1), (2, 4));
    assert!(editor.is_rectangular());
    // La riga corta si ferma alla sua fine: niente spazio virtuale.
    assert_eq!(editor.copy_text(), "bcd\ny\nnop");
    assert!(editor.handle(Message::Key(KeyInput::text("-"))));
    assert_eq!(editor.text(), "a-ef\nx-\nm-qr\n");
}

#[test]
fn rectangle_cut_and_column_paste() {
    let mut editor = Editor::from_text("abc\ndef\n");
    drag_rectangle(&mut editor, (0, 1), (1, 2));
    assert_eq!(editor.copy_text(), "b\ne");
    assert!(editor.delete_selected());
    assert_eq!(editor.text(), "ac\ndf\n");
    editor.set_selection(Selection::caret(ByteOffset(2)));
    assert!(editor.paste_rectangle("1\n2\n3"));
    assert_eq!(editor.text(), "ac1\ndf2\n  3");
}

#[test]
fn alt_shift_arrows_extend_the_rectangle() {
    let mut editor = Editor::from_text("abc\ndef\n");
    editor.handle(Message::RectKey(Key::Right));
    editor.handle(Message::RectKey(Key::Down));
    assert_eq!(editor.copy_text(), "a\nd");
    editor.handle(Message::Click {
        line: 0,
        column: 0,
        extend: false,
    });
    assert!(!editor.is_rectangular());
}

#[test]
fn scrollbars_clamp_to_the_document_and_track_the_longest_line() {
    let text: String = (0..200)
        .map(|index| format!("riga {index} con una coda lunga abbastanza\n"))
        .collect();
    let mut editor = Editor::from_text(&text);
    editor.set_viewport(10, 20);
    assert!(editor.scroll_to_row(50));
    assert_eq!(editor.top_line(), 50);
    assert!(!editor.scroll_to_row(50));
    editor.scroll_to_row(10_000);
    assert_eq!(editor.top_line(), editor.visual_line_count() - 10);
    assert!(editor.max_columns() > 30);
    editor.scroll_to_column(5);
    assert_eq!(editor.left_column(), 5);
    editor.scroll_to_column(10_000);
    assert_eq!(editor.left_column() as usize, editor.max_columns() - 20);
    // Il massimo cresce in modo incrementale e non ricala finché non si
    // ricarica il documento (la barra può restare un po' più larga).
    let length = editor.text().len() as u64;
    editor.set_selection(Selection {
        anchor: ByteOffset(0),
        head: ByteOffset(length),
    });
    assert!(editor.insert("corto\n"));
    assert!(editor.max_columns() >= 5);
    assert_eq!(Editor::from_text("corto\n").max_columns(), 5);
}

fn select(editor: &mut Editor, from: u64, to: u64) {
    editor.set_selection(Selection {
        anchor: ByteOffset(from),
        head: ByteOffset(to),
    });
}

#[test]
fn dragging_selected_text_moves_it_in_one_undo_step() {
    let mut e = Editor::from_text("uno due tre\nquattro\n");
    select(&mut e, 4, 8); // «due »
    assert!(e.is_in_selection(0, 5));
    assert!(!e.is_in_selection(0, 9));
    assert!(!e.is_in_selection(1, 2));
    // Avanti: dopo «quattro».
    assert!(e.handle(Message::DropText {
        line: 1,
        column: 7,
        copy: false
    }));
    assert_eq!(e.text(), "uno tre\nquattrodue \n");
    assert_eq!(e.selected_text(), "due ");
    assert!(e.undo());
    assert_eq!(e.text(), "uno due tre\nquattro\n", "un solo passo");
    // Indietro: in testa al documento.
    select(&mut e, 8, 11); // «tre»
    assert!(e.handle(Message::DropText {
        line: 0,
        column: 0,
        copy: false
    }));
    assert_eq!(e.text(), "treuno due \nquattro\n");
    assert_eq!(e.selected_text(), "tre");
    // Con Ctrl si copia.
    select(&mut e, 0, 3);
    assert!(e.handle(Message::DropText {
        line: 1,
        column: 0,
        copy: true
    }));
    assert_eq!(e.text(), "treuno due \ntrequattro\n");
    assert_eq!(e.selected_text(), "tre");
    // Rilasciato dentro la selezione: solo il cursore nel punto.
    select(&mut e, 0, 6);
    assert!(!e.handle(Message::DropText {
        line: 0,
        column: 2,
        copy: false
    }));
    assert_eq!(e.text(), "treuno due \ntrequattro\n");
    assert_eq!(e.selection(), Selection::caret(ByteOffset(2)));
}

#[test]
fn middle_click_moves_the_caret_without_selecting() {
    let mut e = Editor::from_text("alfa beta\ngamma\n");
    select(&mut e, 0, 4);
    assert!(e.handle(Message::MiddleClick { line: 1, column: 3 }));
    assert_eq!(e.selection(), Selection::caret(ByteOffset(13)));
    assert!(!e.handle(Message::MouseUp));
}

/// Stress deterministico con modello di riferimento: sequenze casuali
/// (LCG, semi fissi) di edit, movimento, undo/redo, fold e highlight su
/// documenti ostili (vuoto, solo newline, CRLF, tab, unicode largo, NUL).
///
/// Il modello è la storia lineare: una lista di testi e un indice. Ogni
/// passo che cambia il testo tronca la lista dopo l'indice e aggiunge il
/// nuovo testo (il redo si perde, come in ogni editor a storia lineare);
/// undo e redo spostano l'indice. A **ogni** passo il testo dell'editor
/// è quello del modello, le profondità di undo e redo coincidono, e
/// `undo()`/`redo()` restituiscono vero solo se il modello può muoversi.
/// Un passo che non cambia il testo non deve creare un passo di
/// annullamento (Ctrl+Z che non fa niente di visibile). Il limite di 256
/// passi si applica anche al modello. Invarianti strutturali: selezione
/// entro il testo e su confini di carattere.
#[test]
fn operazioni_casuali_mai_panico_e_undo_redo_coerenti() {
    fn lcg(state: &mut u64) -> u64 {
        *state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        *state >> 33
    }
    fn rnd(state: &mut u64, bound: usize) -> usize {
        if bound == 0 {
            0
        } else {
            (lcg(state) as usize) % bound
        }
    }
    fn boundary_near(text: &str, at: usize) -> u64 {
        let mut at = at.min(text.len());
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        at as u64
    }

    /// Storia lineare di riferimento.
    struct Model {
        states: Vec<String>,
        index: usize,
    }
    impl Model {
        const LIMIT: usize = 256;
        fn edit(&mut self, text: &str) {
            self.states.truncate(self.index + 1);
            self.states.push(text.to_string());
            self.index += 1;
            if self.states.len() > Self::LIMIT + 1 {
                self.states.remove(0);
                self.index -= 1;
            }
        }
        fn current(&self) -> &str {
            &self.states[self.index]
        }
        fn undo_depth(&self) -> usize {
            self.index
        }
        fn redo_depth(&self) -> usize {
            self.states.len() - 1 - self.index
        }
    }

    let fragments = [
        "x",
        "parola ",
        "\\begin{itemize}\n",
        "\n\n",
        "\t",
        "àéîøü ",
        "日本語",
        "\r\n",
        "{}",
        "\u{0}",
        "                    ",
        "\\end{itemize}\n",
    ];
    let docs = [
        "",
        "\n",
        "a",
        "\\documentclass{article}\n\\begin{document}\nCiao àè 日\n\\end{document}\n",
        "riga1\r\nriga2\triga3\r\n",
        "\u{0}nul\u{0}\nseconda\n",
    ];

    let mut checked_steps = 0usize;
    let mut longest_redo = 0usize;
    let mut hit_limit = false;
    // Due modalità: istantanea intera (documenti normali) e lettura a
    // pezzi (documenti enormi in modifica): stesso modello, stesse verifiche.
    for pieces in [false, true] {
        for (di, initial) in docs.iter().enumerate() {
            for seed in 0..8u64 {
                let ctx = format!("doc {di} seme {seed} pezzi {pieces}");
                let mut state = 0x9e37_79b9_7f4a_7c15u64
                    ^ ((di as u64 + 1) * 0x2545_f491)
                    ^ (seed.wrapping_mul(0x5851_f42d_4c95_7f2d));
                let mut e = Editor::from_text(initial);
                if pieces {
                    e.force_pieces();
                }
                let mut model = Model {
                    states: vec![(*initial).to_string()],
                    index: 0,
                };
                // Metà dei semi con molti edit: supera il limite dei 256 passi.
                let (steps, history_weight) = if seed % 2 == 0 {
                    (1500, 10)
                } else {
                    (2500, 30)
                };
                for step in 0..steps {
                    let before = e.text().to_string();
                    let choice = rnd(&mut state, history_weight);
                    let choice = if choice >= 10 {
                        // Pesi extra: solo edit, per allungare la storia.
                        0
                    } else {
                        choice
                    };
                    match choice {
                        2 => {
                            let moved = e.undo();
                            assert_eq!(moved, model.undo_depth() > 0, "{ctx} passo {step}: undo");
                            if moved {
                                model.index -= 1;
                            }
                        }
                        3 => {
                            let moved = e.redo();
                            assert_eq!(moved, model.redo_depth() > 0, "{ctx} passo {step}: redo");
                            if moved {
                                model.index += 1;
                            }
                        }
                        other => {
                            match other {
                                0 => {
                                    let _ = e.insert(fragments[rnd(&mut state, fragments.len())]);
                                }
                                1 => {
                                    let _ = e.delete_selected();
                                }
                                4 => {
                                    let len = e.text().len();
                                    let a = boundary_near(e.text(), rnd(&mut state, len + 1));
                                    let b = boundary_near(e.text(), rnd(&mut state, len + 1));
                                    e.set_selection(Selection {
                                        anchor: ByteOffset(a),
                                        head: ByteOffset(b),
                                    });
                                }
                                5 => {
                                    let k = [
                                        Key::Left,
                                        Key::Right,
                                        Key::Up,
                                        Key::Down,
                                        Key::Home,
                                        Key::End,
                                        Key::Backspace,
                                        Key::Delete,
                                        Key::PageUp,
                                        Key::PageDown,
                                    ][rnd(&mut state, 10)]
                                    .clone();
                                    let _ = key(&mut e, k);
                                }
                                6 => {
                                    let _ = e.fold_all();
                                }
                                7 => {
                                    e.unfold_all();
                                }
                                8 => {
                                    let text_now = e.text().to_string();
                                    let lines = text_now.matches('\n').count() as u64 + 1;
                                    let _ = e.highlight_lines(0, lines + 3);
                                    let _ =
                                        e.paragraph_bounds(rnd(&mut state, (lines + 2) as usize));
                                    let _ = e.is_line_folded(rnd(&mut state, (lines + 2) as usize));
                                }
                                _ => {
                                    let _ = e.handle(Message::MouseUp);
                                }
                            }
                            if e.text() != before {
                                model.edit(e.text());
                            }
                        }
                    }
                    // Barriera: senza, il raggruppamento temporale (300 ms)
                    // fonde passi adiacenti in un unico passo di annullamento.
                    e.break_undo_group();

                    assert_eq!(e.text(), model.current(), "{ctx} passo {step}: testo");
                    let expected_starts: Vec<usize> = std::iter::once(0)
                        .chain(model.current().match_indices('\n').map(|(at, _)| at + 1))
                        .collect();
                    assert_eq!(
                        e.line_starts_for_tests(),
                        expected_starts,
                        "{ctx} passo {step}: inizi riga"
                    );
                    assert_eq!(e.is_piecewise(), pieces, "{ctx}: modalità");
                    assert_eq!(
                        (e.buffer().undo_depth(), e.buffer().redo_depth()),
                        (model.undo_depth(), model.redo_depth()),
                        "{ctx} passo {step}: profondità undo/redo"
                    );
                    let text = e.text();
                    let sel = e.selection();
                    assert!(sel.start().0 <= text.len() as u64, "{ctx}");
                    assert!(sel.end().0 <= text.len() as u64, "{ctx}");
                    assert!(text.is_char_boundary(sel.start().0 as usize), "{ctx}");
                    assert!(text.is_char_boundary(sel.end().0 as usize), "{ctx}");
                    longest_redo = longest_redo.max(model.redo_depth());
                    hit_limit |= model.undo_depth() == Model::LIMIT;
                    checked_steps += 1;
                }

                // Fine sequenza: redo completo fino alla cima della storia,
                // undo completo fino al primo stato conservato, di nuovo redo
                // completo: si torna esattamente alla cima.
                while e.redo() {
                    model.index += 1;
                    assert_eq!(e.text(), model.current(), "{ctx}: redo finale");
                }
                assert_eq!(model.redo_depth(), 0, "{ctx}: redo finale incompleto");
                let tip = e.text().to_string();
                while e.undo() {
                    model.index -= 1;
                    assert_eq!(e.text(), model.current(), "{ctx}: undo completo");
                }
                assert_eq!(model.index, 0, "{ctx}: undo completo incompleto");
                assert_eq!(e.text(), model.states[0], "{ctx}: primo stato");
                if model.states.len() <= Model::LIMIT {
                    assert_eq!(e.text(), *initial, "{ctx}: testo iniziale");
                }
                while e.redo() {}
                assert_eq!(e.text(), tip, "{ctx}: redo completo torna alla cima");
            }
        }
    }
    // Il test deve davvero esercitare i casi difficili.
    assert!(checked_steps >= 2 * 6 * 8 * 1500, "{checked_steps}");
    assert!(longest_redo >= 5, "redo mai profondo: {longest_redo}");
    assert!(hit_limit, "limite dei 256 passi mai raggiunto");
}

/// File aperto via mmap: lo snapshot è la mappa (niente copia), ma
/// edit/undo/redo devono comportarsi come sul percorso posseduto.
#[test]
fn file_mappato_apre_senza_copia_e_si_modifica() {
    let dir = std::env::temp_dir().join(format!("oxi-mapped-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("doc.tex");
    std::fs::write(&path, "alpha\nbeta àé\n\\end{document}\n").unwrap();

    let buffer = oxi_text::TextBuffer::from_path(&path).expect("apertura mappata");
    let mut e = Editor::with_mapped_snapshot_min(buffer, 1);
    assert!(e.snapshot_is_mapped());
    assert_eq!(e.text(), "alpha\nbeta àé\n\\end{document}\n");
    assert_eq!(e.line_count(), 4); // newline finale: ultima riga vuota
    assert_eq!(e.line_text(1), "beta àé");

    // Prima modifica: materializzazione post-edit, poi percorso incrementale.
    e.set_selection(Selection::caret(at(0)));
    assert!(e.insert("PRE "));
    assert!(!e.snapshot_is_mapped());
    assert!(e.text().starts_with("PRE alpha"));
    e.break_undo_group();
    assert!(e.insert("X"));
    assert!(e.text().starts_with("PRE Xalpha"), "{}", e.text());
    assert!(e.undo());
    assert!(e.text().starts_with("PRE alpha"), "{}", e.text());
    assert!(e.undo());
    assert_eq!(e.text(), "alpha\nbeta àé\n\\end{document}\n");
    assert!(e.redo());
    assert!(e.text().starts_with("PRE alpha"), "{}", e.text());

    let _ = std::fs::remove_dir_all(&dir);
}

/// Sotto soglia (file normali) l'istantanea è una copia: un processo
/// esterno che tronca o riscrive il file sul posto non tocca la vista
/// (niente SIGBUS, niente `&str` con byte cambiati sotto).
#[test]
fn file_piccolo_non_usa_snapshot_mappato_e_resiste_al_troncamento() {
    let dir = std::env::temp_dir().join(format!("oxi-trunc-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("doc.tex");
    let original = "àé riga\n".repeat(2_000); // > 1 pagina, multibyte
    std::fs::write(&path, &original).unwrap();

    let e = Editor::open(&path).expect("apertura");
    assert!(!e.snapshot_is_mapped());
    // Troncamento + riscrittura sul posto (come `>` o `write_text`).
    std::fs::write(&path, "x").unwrap();
    assert_eq!(e.text(), original);
    assert_eq!(e.line_text(1999), "àé riga");

    let _ = std::fs::remove_dir_all(&dir);
}

/// Stima in byte della riga più lunga (sopra soglia): conta anche
/// l'ultima riga, senza inizio successivo in `line_starts`.
#[test]
fn larghezza_massima_conta_ultima_riga_sopra_soglia() {
    let text = format!("ab\n{}", "x".repeat(500));
    let buffer = oxi_text::TextBuffer::from_bytes(text.as_bytes()).unwrap();
    let e = Editor::with_mapped_snapshot_min(buffer, 1);
    assert!(e.max_columns() >= 500, "{}", e.max_columns());
}

/// Regressione: Canc a fine riga con il word wrap attivo unisce due
/// righe in una che va a capo; la continuazione (testo senza
/// evidenziazione) va disegnata intera, non troncata alla colonna
/// assoluta della larghezza dello schermo.
#[test]
fn wrap_continuazione_disegnata_intera_dopo_unione_righe() {
    let l1 = "quello che vorrei chiederti e' una disamina onesta e completa di oxipad e raffrontarlo con notepad++ e ultraedit, due degli editor che reputo migliori. vorrei che creassi un documento ";
    let l2 = "/home/andres/ oxi-note.md dove elenchi dettagliatamente e criticamente su cosa deve migliorare oxipad, vuoi a livelli di funzionalita', usabilita' , prestazioni.";
    let mut editor = Editor::from_text(&format!("{l1}\n{l2}\n"));
    editor.set_viewport(10, 205);
    editor.set_word_wrap(true);
    let _ = key(&mut editor, Key::End);
    assert!(key(&mut editor, Key::Delete));
    assert_eq!(editor.text(), format!("{l1}{l2}\n"));
    assert_eq!(
        wrap_geometry(&editor),
        fresh_wrap_geometry(editor.text(), 205)
    );
    let rows = editor.visual_row_for_line(1);
    let drawn: String = (0..rows)
        .map(|row| editor.visible_segment_for_row(0, row, 0, 206))
        .collect::<Vec<_>>()
        .join(" ");
    assert_eq!(drawn, format!("{l1}{l2}").trim_end());
}

/// Riattivare il wrap dopo uno scroll orizzontale non deve lasciare
/// `left_column` a tagliare l'inizio delle righe visuali.
#[test]
fn riattivare_wrap_azzera_lo_scroll_orizzontale() {
    let mut editor = Editor::from_text(&"parola ".repeat(80));
    editor.set_viewport(10, 40);
    assert!(key(&mut editor, Key::End));
    assert!(editor.left_column() > 0);
    editor.set_word_wrap(true);
    assert_eq!(editor.left_column(), 0);
    assert!(
        editor
            .visible_segment_for_row(0, 0, editor.left_column() as usize, 41)
            .starts_with("parola")
    );
}

/// Profilo manuale del costo per tasto sul documento LaTeX da 1 MB del
/// benchmark UI: `cargo test --profile fast -p oxi-editor --lib
/// profilo_costo_per_tasto -- --ignored --nocapture`.
#[test]
#[ignore = "profilo manuale"]
fn profilo_costo_per_tasto() {
    use std::time::Instant;
    let unit = "\\section{Sezione}\nTesto con $x^2$ e \\textbf{grassetto}.\n\\begin{equation}\n  a = b + c\n\\end{equation}\n";
    let text = unit.repeat(1024 * 1024 / unit.len() + 2);
    let mut editor = Editor::from_text(&text[..1024 * 1024]);
    editor.set_highlight_mode(HighlightMode::Latex);
    let len = editor.buffer().len_bytes();
    editor.set_selection(Selection::caret(ByteOffset(len)));
    editor.set_viewport(60, 150);
    let mut totals = [0f64; 7];
    let rounds = 30;
    for _ in 0..rounds {
        let t = Instant::now();
        editor.handle(Message::Key(KeyInput::text("a")));
        totals[0] += t.elapsed().as_secs_f64();
        let t = Instant::now();
        let regions = editor.fold_regions();
        totals[6] += t.elapsed().as_secs_f64();
        std::hint::black_box(&regions);
        let t = Instant::now();
        let _ = editor.fold_markers();
        totals[1] += t.elapsed().as_secs_f64();
        let top = editor.top_line();
        let end = (top + 61).min(editor.line_count());
        let t = Instant::now();
        let spans = editor.highlight_lines(top, end - 1);
        totals[2] += t.elapsed().as_secs_f64();
        let t = Instant::now();
        for line in top..end {
            let _ = editor.indent_guides(line);
            let _ = editor.line_content_columns(line);
        }
        totals[3] += t.elapsed().as_secs_f64();
        let t = Instant::now();
        for (i, line) in (top..end).enumerate() {
            let _ = editor.styled_runs(line, 0, 151, &spans[i]);
        }
        totals[4] += t.elapsed().as_secs_f64();
        let t = Instant::now();
        let _ = editor.cursor_position_of(editor.selection().head);
        let _ = editor.max_columns();
        let _ = editor.visual_line_count();
        totals[5] += t.elapsed().as_secs_f64();
    }
    let names = [
        "handle",
        "fold_markers",
        "highlight",
        "guides+eol",
        "styled_runs",
        "cursor+max",
        "fold_regions",
    ];
    for (name, total) in names.iter().zip(totals) {
        eprintln!("{name:<12} {:8.3} ms/tasto", total * 1000.0 / rounds as f64);
    }
}

#[test]
fn piegatura_segue_le_righe_dopo_invio() {
    let mut editor = Editor::from_text("a\n\\begin{x}\nb\n\\end{x}\n");
    assert_eq!(editor.fold_markers(), vec![(1, false)]);
    assert!(editor.toggle_fold(1));
    assert!(editor.is_line_folded(2));
    editor.set_selection(Selection::caret(ByteOffset(0)));
    key(&mut editor, Key::Enter);
    // Prima il marcatore restava sulla riga 1 e la piega nascondeva
    // la riga sbagliata.
    assert_eq!(editor.fold_markers(), vec![(2, true)]);
    assert!(!editor.is_line_folded(2));
    assert!(editor.is_line_folded(3) && editor.is_line_folded(4));
    // Una modifica dentro la piega la riapre invece di lasciarla storta.
    editor.set_selection(Selection::caret(ByteOffset(
        2 + "\\begin{x}\n".len() as u64,
    )));
    key(&mut editor, Key::Enter);
    assert_eq!(editor.folded_count(), 0);
    assert_eq!(editor.fold_markers(), vec![(2, false)]);
}

/// La cache incrementale dei marcatori coincide sempre con il ricalcolo
/// completo, qualunque sequenza di modifiche si digiti.
#[test]
fn piegatura_incrementale_coincide_con_ricalcolo() {
    let text =
        "\\begin{doc}\nuno\n  due\n  tre\n\\begin{eq}\n  x\n\\end{eq}\nquattro\n\\end{doc}\n";
    let mut editor = Editor::from_text(text);
    let inputs = [
        "a",
        " ",
        "\t",
        "\\",
        "{",
        "}",
        "\\begin{z}",
        "\\end{z}",
        "e",
        "q",
    ];
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    for step in 0..2000 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let len = editor.buffer().len_bytes();
        let mut at = seed % (len + 1);
        while !editor.text().is_char_boundary(at as usize) {
            at -= 1;
        }
        editor.set_selection(Selection::caret(ByteOffset(at)));
        match (seed >> 32) % 7 {
            0 => {
                key(&mut editor, Key::Backspace);
            }
            1 => {
                key(&mut editor, Key::Delete);
            }
            2 => {
                key(&mut editor, Key::Enter);
            }
            _ => typed(
                &mut editor,
                inputs[((seed >> 40) % inputs.len() as u64) as usize],
            ),
        }
        let expected: Vec<usize> = {
            let mut starts: Vec<usize> = editor
                .fold_regions()
                .into_iter()
                .map(|(start, _)| start)
                .collect();
            starts.dedup();
            starts
        };
        let got: Vec<usize> = editor
            .fold_markers()
            .into_iter()
            .map(|(line, _)| line)
            .collect();
        assert_eq!(got, expected, "passo {step}: {:?}", editor.text());
    }
}

/// Costo della modifica di un file enorme (misura, non asserzione):
/// `OXIPAD_HUGE_FILE=/percorso cargo test --profile fast -p oxi-editor
/// -- --ignored costo_modifica_file_enorme --nocapture`.
#[test]
#[ignore = "misura su file enorme fornito dall'esterno"]
fn costo_modifica_file_enorme() {
    use std::time::Instant;
    fn rss_mb() -> u64 {
        std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|s| {
                s.lines()
                    .find(|l| l.starts_with("VmRSS:"))
                    .and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
            })
            .unwrap_or(0)
            / 1024
    }
    let Ok(path) = std::env::var("OXIPAD_HUGE_FILE") else {
        return;
    };
    let t = Instant::now();
    let buffer = oxi_text::TextBuffer::from_path(&path).expect("apertura");
    let mut e = Editor::new(buffer);
    println!(
        "apertura: {:?}, RSS {} MB, righe {}",
        t.elapsed(),
        rss_mb(),
        e.line_count()
    );
    let t = Instant::now();
    assert!(e.insert("x"));
    println!(
        "primo tasto (inizio file): {:?}, RSS {} MB",
        t.elapsed(),
        rss_mb()
    );
    let mut worst = std::time::Duration::ZERO;
    let t = Instant::now();
    for _ in 0..20 {
        let k = Instant::now();
        assert!(e.insert("y"));
        e.break_undo_group();
        worst = worst.max(k.elapsed());
    }
    println!(
        "20 tasti a inizio file: media {:?}, peggiore {worst:?}",
        t.elapsed() / 20
    );
    let k = Instant::now();
    assert!(e.insert("\n"));
    println!("a capo a inizio file: {:?}", k.elapsed());
    let k = Instant::now();
    assert!(e.undo());
    println!("undo: {:?}, RSS {} MB", k.elapsed(), rss_mb());
}

/// Documento a pezzi: digitare, cancellare, andare a capo, muoversi,
/// selezionare, annullare e disegnare (righe ed evidenziazione) non fanno
/// mai una copia intera del testo.
#[test]
fn documento_a_pezzi_nessuna_copia_intera_sul_percorso_caldo() {
    let text: String = (0..5000)
        .map(|n| format!("riga {n} con àccenti e \t tab 日本\n"))
        .collect();
    let mut e = Editor::from_text(&text);
    e.force_pieces();
    let before = crate::materializations();
    e.set_selection(Selection::caret(ByteOffset(text.len() as u64 / 2)));
    for round in 0..50 {
        for c in ["a", "è", "日", "(", ")", "{", "\"", " "] {
            let _ = e.handle(Message::Key(KeyInput::text(c)));
        }
        let _ = key(&mut e, Key::Enter);
        let _ = key(&mut e, Key::Tab);
        let _ = key(&mut e, Key::Backspace);
        let _ = key(&mut e, Key::Delete);
        for k in [
            Key::Left,
            Key::Right,
            Key::Up,
            Key::Down,
            Key::Home,
            Key::End,
        ] {
            let _ = key(&mut e, k.clone());
            let _ = shift(&mut e, k);
        }
        let _ = e.handle(Message::Key(KeyInput::new(Key::Left).ctrl()));
        let _ = e.handle(Message::Key(KeyInput::new(Key::Right).ctrl()));
        let _ = key(&mut e, Key::PageDown);
        let _ = key(&mut e, Key::PageUp);
        if round % 5 == 0 {
            let _ = e.undo();
            let _ = e.redo();
        }
        let (line, _) = e.cursor_position_of(e.selection().head);
        let first = line.saturating_sub(20);
        for n in first..first + 40 {
            let _ = e.line_text(n);
        }
        let _ = e.highlight_lines(first, first + 40);
        let _ = e.fold_markers();
        let _ = e.selected_text();
        e.break_undo_group();
    }
    let _ = key(&mut e, Key::End);
    assert_eq!(
        crate::materializations(),
        before,
        "una copia intera del testo sul percorso caldo"
    );
    // Il contenuto resta giusto: confronto finale con il testo intero.
    let whole = e.text().to_string();
    assert_eq!(crate::materializations(), before + 1);
    let lines: Vec<&str> = whole.split('\n').collect();
    assert_eq!(lines.len() as u64, e.line_count());
    for (n, line) in lines.iter().enumerate() {
        assert_eq!(
            e.line_text(n as u64),
            line.trim_end_matches('\r'),
            "riga {n}"
        );
    }
}

#[test]
fn reloaded_editor_instances_have_distinct_render_fingerprints() {
    let first = Editor::from_text("stesso contenuto\n");
    let second = Editor::from_text("stesso contenuto\n");
    assert_eq!(first.revision(), second.revision());
    assert_ne!(first.render_fingerprint(), second.render_fingerprint());
}

#[test]
fn line_ending_label_follows_edits_and_undo() {
    let mut e = Editor::from_text("uno\ndue\n");
    assert_eq!(e.line_ending_label(), "LF");
    assert!(e.replace_as_step(3, 4, "\r\n"));
    assert_eq!(e.line_ending_label(), "CRLF");
    assert!(e.undo());
    assert_eq!(e.line_ending_label(), "LF");
    assert_eq!(Editor::from_text("a\rb").line_ending_label(), "CR");
}

/// Cursore, Backspace e Canc trattano un grafema come un solo carattere.
#[test]
fn caret_and_deletion_step_over_whole_graphemes() {
    let family = "👨‍👩‍👧";
    let text = format!("a{family}e\u{301}中b");
    let mut editor = Editor::from_text(&text);
    let mut stops = vec![0];
    while (editor.cursor().0 as usize) < text.len() {
        editor.handle(Message::Key(KeyInput::new(Key::Right)));
        stops.push(editor.cursor().0 as usize);
    }
    let after_family = 1 + family.len();
    let expected = vec![
        0,
        1,
        after_family,
        after_family + 3,
        after_family + 6,
        after_family + 7,
    ];
    assert_eq!(stops, expected);
    let mut back = vec![text.len()];
    while editor.cursor().0 > 0 {
        editor.handle(Message::Key(KeyInput::new(Key::Left)));
        back.push(editor.cursor().0 as usize);
    }
    back.reverse();
    assert_eq!(back, expected);

    editor.set_selection(Selection::caret(ByteOffset(after_family as u64)));
    editor.handle(Message::Key(KeyInput::new(Key::Backspace)));
    assert_eq!(editor.text(), "ae\u{301}中b");
    editor.handle(Message::Key(KeyInput::new(Key::Delete)));
    assert_eq!(editor.text(), "a中b");
}

/// Colonne, clic, selezione e disegno usano la stessa griglia.
#[test]
fn wide_characters_take_two_cells_everywhere() {
    let mut editor = Editor::from_text("中文ab\n\tè中x");
    assert_eq!(editor.line_content_columns(0), 6);
    assert_eq!(editor.offset_for(0, 4), ByteOffset(6));
    assert_eq!(editor.offset_for_char(0, 3), ByteOffset(7));
    editor.handle(Message::Key(KeyInput::new(Key::End)));
    assert_eq!(editor.cursor_position(), (0, 6));
    editor.set_selection(Selection {
        anchor: ByteOffset(3),
        head: ByteOffset(6),
    });
    assert_eq!(editor.selection_columns(0), Some((2, 4)));
    assert_eq!(
        editor.plain_runs(0, 0, 20),
        vec![
            (0, "中".to_string()),
            (2, "文".to_string()),
            (4, "ab".to_string())
        ]
    );
    // Bordo sinistro a metà di un carattere largo: uno spazio.
    assert_eq!(editor.visible_segment(0, 1, 20), " 文ab");
    let tab = editor.metrics().tab_width as u64;
    assert_eq!(editor.line_content_columns(1), tab + 4);
}

/// L'a capo non spezza un carattere largo fra due righe.
#[test]
fn wrap_keeps_wide_characters_whole() {
    let mut editor = Editor::from_text("中文字符测试");
    editor.set_word_wrap(true);
    editor.set_viewport(10, 5);
    let rows: Vec<String> = (0..editor.visual_line_count())
        .map(|row| editor.visible_segment_for_row(0, row, 0, 6))
        .collect();
    assert_eq!(rows, ["中文", "字符", "测试"]);
}
