use super::*;

#[test]
fn insert_and_replace() {
    let mut buffer = TextBuffer::from_bytes("hello world").unwrap();
    buffer
        .apply(vec![Edit::insert(ByteOffset(5), ",")])
        .unwrap();
    buffer
        .apply(vec![Edit::replace(ByteOffset(0), ByteOffset(5), "hi")])
        .unwrap();
    assert_eq!(buffer.text(), "hi, world");
}

#[test]
fn batch_edits_are_atomic_and_sorted() {
    let mut buffer = TextBuffer::from_bytes("abcdef").unwrap();
    buffer
        .apply(vec![
            Edit::insert(ByteOffset(5), "X"),
            Edit::insert(ByteOffset(1), "Y"),
            Edit::replace(ByteOffset(3), ByteOffset(4), "Z"),
        ])
        .unwrap();
    assert_eq!(buffer.text(), "aYbcZeXf");
    buffer.undo();
    assert_eq!(buffer.text(), "abcdef");
    buffer.redo();
    assert_eq!(buffer.text(), "aYbcZeXf");
}

#[test]
fn multibyte_offsets() {
    let mut buffer = TextBuffer::from_bytes("città 😀ab").unwrap();
    let emoji = ByteOffset("città ".len() as u64);
    assert_eq!(buffer.char_of_byte(emoji).unwrap(), CharOffset(6));
    assert_eq!(buffer.utf16_of_byte(emoji).unwrap(), Utf16Offset(6));
    assert_eq!(buffer.byte_of_char(CharOffset(6)).unwrap(), emoji);
}

#[test]
fn crlf_lines() {
    let mut buffer = TextBuffer::from_bytes("a\r\nb\r\n").unwrap();
    assert_eq!(buffer.line_count(), 3);
    assert_eq!(
        buffer.point_of_byte(ByteOffset(3)).unwrap(),
        Point { line: 1, column: 0 }
    );
}

#[test]
fn ten_thousand_cursors_one_transaction() {
    let line = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde\n";
    let source = line.repeat(10_000);
    let mut buffer = TextBuffer::from_bytes(source.clone()).unwrap();
    let edits: Vec<Edit> = (0..10_000)
        .map(|index| Edit::insert(ByteOffset(index * 64), "X"))
        .collect();
    let started = std::time::Instant::now();
    buffer.apply(edits).unwrap();
    let elapsed = started.elapsed();
    assert!(buffer.text().starts_with('X'));
    assert!(buffer.len_bytes() as usize == source.len() + 10_000);
    assert!(elapsed.as_millis() < 16, "batch took {elapsed:?}");
}

#[test]
fn overlapping_edits_are_rejected() {
    let mut buffer = TextBuffer::from_bytes("abcdef").unwrap();
    assert!(
        buffer
            .apply(vec![
                Edit::replace(ByteOffset(0), ByteOffset(3), "x"),
                Edit::replace(ByteOffset(2), ByteOffset(4), "y"),
            ])
            .is_err()
    );
}

#[test]
fn invalid_utf8_is_rejected() {
    assert!(TextBuffer::from_bytes(vec![0xff, 0xfe]).is_err());
}

/// Buffer with the grouping clock frozen; [`advance_clock`] moves it.
fn frozen_buffer(text: &str) -> TextBuffer {
    let mut buffer = TextBuffer::from_bytes(text).unwrap();
    buffer.now_override = Some(std::time::Instant::now());
    buffer
}

fn advance_clock(buffer: &mut TextBuffer, delta: std::time::Duration) {
    let now = buffer.now_override.expect("clock must be frozen");
    buffer.now_override = Some(now + delta);
}

fn ms(value: u64) -> std::time::Duration {
    std::time::Duration::from_millis(value)
}

fn byte_index_at_char(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map(|(byte, _)| byte)
        .unwrap_or(text.len())
}

fn lcg(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    *state >> 33
}

#[test]
fn typing_burst_merges_into_one_undo_step() {
    let mut buffer = frozen_buffer("");
    assert_eq!(
        buffer.undo_group_window(),
        std::time::Duration::from_millis(300)
    );
    buffer
        .apply(vec![Edit::insert(ByteOffset(0), "h")])
        .unwrap();
    advance_clock(&mut buffer, ms(100));
    buffer
        .apply(vec![Edit::insert(ByteOffset(1), "i")])
        .unwrap();
    advance_clock(&mut buffer, ms(100));
    buffer
        .apply(vec![Edit::insert(ByteOffset(2), "!")])
        .unwrap();
    assert_eq!(buffer.text(), "hi!");
    assert_eq!(buffer.undo_depth(), 1);
    assert!(buffer.undo());
    assert_eq!(buffer.text(), "");
    assert!(!buffer.undo());
    assert!(buffer.redo());
    assert_eq!(buffer.text(), "hi!");
}

#[test]
fn barrier_splits_group() {
    let mut buffer = frozen_buffer("");
    buffer
        .apply(vec![Edit::insert(ByteOffset(0), "a")])
        .unwrap();
    buffer
        .apply(vec![Edit::insert(ByteOffset(1), "b")])
        .unwrap();
    assert_eq!(buffer.undo_depth(), 1);
    buffer.break_undo_group();
    buffer
        .apply(vec![Edit::insert(ByteOffset(2), "c")])
        .unwrap();
    assert_eq!(buffer.undo_depth(), 2);
    assert!(buffer.undo());
    assert_eq!(buffer.text(), "ab");
    assert!(buffer.undo());
    assert_eq!(buffer.text(), "");
    assert!(buffer.redo());
    assert_eq!(buffer.text(), "ab");
    assert!(buffer.redo());
    assert_eq!(buffer.text(), "abc");
}

#[test]
fn window_expiry_splits_group() {
    let mut buffer = frozen_buffer("");
    buffer
        .apply(vec![Edit::insert(ByteOffset(0), "a")])
        .unwrap();
    // 100 ms after the previous edit: merges (sliding window).
    advance_clock(&mut buffer, ms(100));
    buffer
        .apply(vec![Edit::insert(ByteOffset(1), "b")])
        .unwrap();
    assert_eq!(buffer.undo_depth(), 1);
    // 301 ms after the previous edit (401 ms after the group started): a
    // new step, because expiry is measured from the last edit.
    advance_clock(&mut buffer, ms(301));
    buffer
        .apply(vec![Edit::insert(ByteOffset(2), "c")])
        .unwrap();
    assert_eq!(buffer.undo_depth(), 2);
    assert!(buffer.undo());
    assert_eq!(buffer.text(), "ab");
    assert!(buffer.undo());
    assert_eq!(buffer.text(), "");
}

#[test]
fn zero_window_disables_grouping() {
    let mut buffer = frozen_buffer("").with_undo_group_window(std::time::Duration::ZERO);
    buffer
        .apply(vec![Edit::insert(ByteOffset(0), "a")])
        .unwrap();
    buffer
        .apply(vec![Edit::insert(ByteOffset(1), "b")])
        .unwrap();
    assert_eq!(buffer.undo_depth(), 2);
    assert!(buffer.undo());
    assert_eq!(buffer.text(), "a");
}

#[test]
fn non_contiguous_and_multi_range_edits_split() {
    let mut buffer = frozen_buffer("abcd");
    buffer
        .apply(vec![Edit::insert(ByteOffset(4), "X")])
        .unwrap();
    // Far from the previous edit end (5): new step.
    buffer
        .apply(vec![Edit::insert(ByteOffset(0), "Y")])
        .unwrap();
    assert_eq!(buffer.undo_depth(), 2);
    assert_eq!(buffer.text(), "YabcdX");
    // A multi-range transaction never merges, and the following
    // single edit cannot merge into it either.
    buffer
        .apply(vec![
            Edit::insert(ByteOffset(6), "Z"),
            Edit::insert(ByteOffset(0), "W"),
        ])
        .unwrap();
    assert_eq!(buffer.undo_depth(), 3);
    buffer
        .apply(vec![Edit::insert(ByteOffset(8), "!")])
        .unwrap();
    assert_eq!(buffer.text(), "WYabcdXZ!");
    assert_eq!(buffer.undo_depth(), 4);
    assert!(buffer.undo());
    assert_eq!(buffer.text(), "WYabcdXZ");
    assert!(buffer.undo());
    assert_eq!(buffer.text(), "YabcdX");
    assert!(buffer.undo());
    assert_eq!(buffer.text(), "abcdX");
    assert!(buffer.undo());
    assert_eq!(buffer.text(), "abcd");
}

#[test]
fn undo_and_redo_break_group() {
    let mut buffer = frozen_buffer("");
    buffer
        .apply(vec![Edit::insert(ByteOffset(0), "a")])
        .unwrap();
    buffer
        .apply(vec![Edit::insert(ByteOffset(1), "b")])
        .unwrap();
    assert_eq!(buffer.undo_depth(), 1);
    assert!(buffer.undo());
    assert!(buffer.redo());
    assert_eq!(buffer.text(), "ab");
    // Same instant, contiguous position: still a new step after redo.
    buffer
        .apply(vec![Edit::insert(ByteOffset(2), "c")])
        .unwrap();
    assert_eq!(buffer.undo_depth(), 2);
    assert!(buffer.undo());
    assert_eq!(buffer.text(), "ab");
    assert!(buffer.undo());
    assert_eq!(buffer.text(), "");
}

#[test]
fn backspace_burst_merges() {
    let mut buffer = frozen_buffer("hello");
    buffer
        .apply(vec![Edit::replace(ByteOffset(4), ByteOffset(5), "")])
        .unwrap();
    advance_clock(&mut buffer, ms(50));
    buffer
        .apply(vec![Edit::replace(ByteOffset(3), ByteOffset(4), "")])
        .unwrap();
    advance_clock(&mut buffer, ms(50));
    buffer
        .apply(vec![Edit::replace(ByteOffset(2), ByteOffset(3), "")])
        .unwrap();
    assert_eq!(buffer.text(), "he");
    assert_eq!(buffer.undo_depth(), 1);
    assert!(buffer.undo());
    assert_eq!(buffer.text(), "hello");
    assert!(buffer.redo());
    assert_eq!(buffer.text(), "he");
}

#[test]
fn forward_delete_burst_merges_and_mixed_direction_splits() {
    let mut buffer = frozen_buffer("hello");
    buffer
        .apply(vec![Edit::replace(ByteOffset(0), ByteOffset(1), "")])
        .unwrap();
    buffer
        .apply(vec![Edit::replace(ByteOffset(0), ByteOffset(1), "")])
        .unwrap();
    assert_eq!(buffer.text(), "llo");
    assert_eq!(buffer.undo_depth(), 1);
    assert!(buffer.undo());
    assert_eq!(buffer.text(), "hello");

    let mut buffer = frozen_buffer("abcd");
    // Two backspaces establish a backward run over "bc".
    buffer
        .apply(vec![Edit::replace(ByteOffset(2), ByteOffset(3), "")])
        .unwrap();
    buffer
        .apply(vec![Edit::replace(ByteOffset(1), ByteOffset(2), "")])
        .unwrap();
    assert_eq!(buffer.undo_depth(), 1);
    // A forward delete at the gap is a different run.
    buffer
        .apply(vec![Edit::replace(ByteOffset(1), ByteOffset(2), "")])
        .unwrap();
    assert_eq!(buffer.text(), "a");
    assert_eq!(buffer.undo_depth(), 2);
    assert!(buffer.undo());
    assert_eq!(buffer.text(), "ad");
    assert!(buffer.undo());
    assert_eq!(buffer.text(), "abcd");
}

#[test]
fn insert_then_backspace_and_replace_do_not_merge() {
    let mut buffer = frozen_buffer("");
    buffer
        .apply(vec![Edit::insert(ByteOffset(0), "a")])
        .unwrap();
    buffer
        .apply(vec![Edit::insert(ByteOffset(1), "b")])
        .unwrap();
    buffer
        .apply(vec![Edit::replace(ByteOffset(1), ByteOffset(2), "")])
        .unwrap();
    assert_eq!(buffer.undo_depth(), 2);
    assert!(buffer.undo());
    assert_eq!(buffer.text(), "ab");

    let mut buffer = frozen_buffer("xy");
    buffer
        .apply(vec![Edit::replace(ByteOffset(0), ByteOffset(1), "a")])
        .unwrap();
    // Contiguous with the replacement's end, but replacements are not
    // groupable, so typing after one starts a new step.
    buffer
        .apply(vec![Edit::insert(ByteOffset(1), "b")])
        .unwrap();
    assert_eq!(buffer.text(), "aby");
    assert_eq!(buffer.undo_depth(), 2);
    assert!(buffer.undo());
    assert_eq!(buffer.text(), "ay");
    assert!(buffer.undo());
    assert_eq!(buffer.text(), "xy");
}

#[test]
fn random_edits_undo_redo_match_a_string_model() {
    let original = "αβγ\nhello 😀 world\nfine";
    // One snapshot per undo step: grouping off for this model test.
    let mut buffer = TextBuffer::from_bytes(original)
        .unwrap()
        .with_undo_group_window(std::time::Duration::ZERO);
    let mut model = original.to_string();
    let mut snapshots = vec![model.clone()];
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;

    for _ in 0..200 {
        let character_count = model.chars().count();
        let operation = (lcg(&mut state) % 3) as usize;
        let inserted = ["a", "é", "😀", "\n", "xyz"][(lcg(&mut state) as usize) % 5];

        if operation == 0 || character_count == 0 {
            let position = (lcg(&mut state) as usize) % (character_count + 1);
            let byte = byte_index_at_char(&model, position);
            model.insert_str(byte, inserted);
            buffer
                .apply(vec![Edit::insert(ByteOffset(byte as u64), inserted)])
                .unwrap();
        } else {
            let start = (lcg(&mut state) as usize) % (character_count + 1);
            let remaining = character_count - start;
            let end = start + (lcg(&mut state) as usize) % (remaining + 1);
            let start_byte = byte_index_at_char(&model, start);
            let end_byte = byte_index_at_char(&model, end);
            let replacement = if operation == 1 { inserted } else { "" };
            model.replace_range(start_byte..end_byte, replacement);
            buffer
                .apply(vec![Edit::replace(
                    ByteOffset(start_byte as u64),
                    ByteOffset(end_byte as u64),
                    replacement,
                )])
                .unwrap();
        }
        snapshots.push(model.clone());
        assert_eq!(buffer.text(), model);
    }

    let edits = snapshots.len() - 1;
    for _ in 0..edits {
        assert!(buffer.undo());
    }
    assert_eq!(buffer.text(), original);
    for _ in 0..edits {
        assert!(buffer.redo());
    }
    assert_eq!(buffer.text().as_str(), snapshots.last().unwrap().as_str());
}

fn naive_line_starts(text: &str) -> Vec<u64> {
    let mut starts = vec![0u64];
    for (index, byte) in text.bytes().enumerate() {
        if byte == b'\n' {
            starts.push(index as u64 + 1);
        }
    }
    starts
}

/// The cached `line_starts` (built before the edits, so every step goes
/// through the incremental splice) must equal a naive recompute from
/// the model after each edit, undo and redo.
#[test]
fn line_starts_match_naive_after_random_edit_undo_redo() {
    let original = "αβγ\nhello 😀 world\nfine\n";
    let mut buffer = TextBuffer::from_bytes(original)
        .unwrap()
        .with_undo_group_window(std::time::Duration::ZERO);
    // Prime the cache: subsequent edits/undo/redo must splice it.
    assert_eq!(buffer.line_count(), 4);
    assert_eq!(buffer.line_starts(), naive_line_starts(original).as_slice());

    let mut model = original.to_string();
    let mut snapshots = vec![model.clone()];
    let mut state = 0xdead_beef_cafe_f00d_u64;

    for _ in 0..200 {
        let character_count = model.chars().count();
        let operation = (lcg(&mut state) % 3) as usize;
        let inserted = ["a", "é", "😀", "\n", "x\ny\n", "\r\n"][(lcg(&mut state) as usize) % 6];

        if operation == 0 || character_count == 0 {
            let position = (lcg(&mut state) as usize) % (character_count + 1);
            let byte = byte_index_at_char(&model, position);
            model.insert_str(byte, inserted);
            buffer
                .apply(vec![Edit::insert(ByteOffset(byte as u64), inserted)])
                .unwrap();
        } else {
            let start = (lcg(&mut state) as usize) % (character_count + 1);
            let remaining = character_count - start;
            let end = start + (lcg(&mut state) as usize) % (remaining + 1);
            let start_byte = byte_index_at_char(&model, start);
            let end_byte = byte_index_at_char(&model, end);
            let replacement = if operation == 1 { inserted } else { "" };
            model.replace_range(start_byte..end_byte, replacement);
            buffer
                .apply(vec![Edit::replace(
                    ByteOffset(start_byte as u64),
                    ByteOffset(end_byte as u64),
                    replacement,
                )])
                .unwrap();
        }
        snapshots.push(model.clone());
        assert_eq!(buffer.text(), model);
        let expected = naive_line_starts(&model);
        assert_eq!(buffer.line_starts(), expected.as_slice());
        assert_eq!(buffer.line_count(), expected.len() as u64);
        // `point_of_byte` agrees with the naive starts at EOF.
        let point = buffer
            .point_of_byte(ByteOffset(model.len() as u64))
            .unwrap();
        let last = expected.len() as u64 - 1;
        assert_eq!(point.line, last);
        assert_eq!(point.column, model.len() as u64 - expected[last as usize]);
    }

    // Undo/redo restore the index through the inverse-edit splice.
    let edits = snapshots.len() - 1;
    let mut expected_index = edits;
    for _ in 0..edits {
        assert!(buffer.undo());
        expected_index -= 1;
        let expected_text = &snapshots[expected_index];
        assert_eq!(buffer.text().as_str(), expected_text.as_str());
        assert_eq!(
            buffer.line_starts(),
            naive_line_starts(expected_text).as_slice()
        );
    }
    for snapshot in snapshots.iter().skip(1) {
        assert!(buffer.redo());
        assert_eq!(buffer.text().as_str(), snapshot.as_str());
        assert_eq!(buffer.line_starts(), naive_line_starts(snapshot).as_slice());
    }
}

/// Multi-edit batches (including edits adjacent to each other and a
/// cache built lazily after edits) keep `line_starts` exact.
#[test]
fn line_starts_match_naive_after_batch_edits() {
    let mut buffer = TextBuffer::from_bytes("a\nb\nc\nd\ne")
        .unwrap()
        .with_undo_group_window(std::time::Duration::ZERO);
    // Cache still `None` here: first edit leaves it `None`, the line
    // query builds it streaming over the pieces.
    buffer
        .apply(vec![
            Edit::replace(ByteOffset(0), ByteOffset(2), "x\ny\n"),
            Edit::insert(ByteOffset(4), "\n"),
            Edit::replace(ByteOffset(6), ByteOffset(8), ""),
        ])
        .unwrap();
    assert_eq!(buffer.text(), "x\ny\nb\n\nc\ne");
    let expected = naive_line_starts("x\ny\nb\n\nc\ne");
    assert_eq!(buffer.line_starts(), expected.as_slice());
    // Now the cache exists: a batch with adjacent edits splices it.
    // In "x\ny\nb\n\nc\ne": insert at 0, delete "y\n" at 2..4, insert
    // "q\nr" before 'c' at 7.
    buffer
        .apply(vec![
            Edit::insert(ByteOffset(0), "p\n"),
            Edit::replace(ByteOffset(2), ByteOffset(4), ""),
            Edit::insert(ByteOffset(7), "q\nr"),
        ])
        .unwrap();
    assert_eq!(buffer.text(), "p\nx\nb\n\nq\nrc\ne");
    let expected = naive_line_starts("p\nx\nb\n\nq\nrc\ne");
    assert_eq!(buffer.line_starts(), expected.as_slice());
    assert!(buffer.undo());
    assert_eq!(buffer.text(), "x\ny\nb\n\nc\ne");
    assert_eq!(
        buffer.line_starts(),
        naive_line_starts("x\ny\nb\n\nc\ne").as_slice()
    );
    assert!(buffer.redo());
    assert_eq!(buffer.line_starts(), expected.as_slice());
}

#[test]
fn text_range_spans_pieces_and_clamps() {
    let mut buffer = TextBuffer::from_bytes("abcdef").unwrap();
    buffer
        .apply(vec![Edit::insert(ByteOffset(3), "XYZ")])
        .unwrap();
    buffer
        .apply(vec![Edit::replace(ByteOffset(0), ByteOffset(1), "α")])
        .unwrap();
    let full = buffer.text();
    assert_eq!(full, "αbcXYZdef");
    // Ranges crossing piece boundaries.
    assert_eq!(buffer.text_range(0, full.len() as u64), full);
    assert_eq!(buffer.text_range(2, 7), "bcXYZ");
    assert_eq!(buffer.text_range(5, 9), "YZde");
    assert_eq!(buffer.text_range(0, 2), "α");
    assert_eq!(buffer.text_range(2, 2), "");
    // Clamping to bounds, inverted range.
    assert_eq!(buffer.text_range(0, u64::MAX), full);
    assert_eq!(buffer.text_range(u64::MAX, u64::MAX), "");
    assert_eq!(buffer.text_range(7, 3), "");
    // Every single-byte-aligned char-boundary range matches slicing.
    let boundaries: Vec<u64> = full
        .char_indices()
        .map(|(index, _)| index as u64)
        .chain(std::iter::once(full.len() as u64))
        .collect();
    for &start in &boundaries {
        for &end in &boundaries {
            if start <= end {
                assert_eq!(
                    buffer.text_range(start, end),
                    &full[start as usize..end as usize]
                );
            }
        }
    }
}

#[test]
fn apply_rejects_invalid_edits_with_unchanged_errors() {
    let mut buffer = TextBuffer::from_bytes("città 😀ab").unwrap();
    let before = buffer.text();
    // Out of bounds (end past EOF): OverlappingEdits, as before.
    assert_eq!(
        buffer.apply(vec![Edit::replace(
            ByteOffset(0),
            ByteOffset(before.len() as u64 + 1),
            "x"
        )]),
        Err(BufferError::OverlappingEdits)
    );
    // start > end.
    assert_eq!(
        buffer.apply(vec![Edit::replace(ByteOffset(3), ByteOffset(1), "x")]),
        Err(BufferError::OverlappingEdits)
    );
    // Inside the multi-byte 'à' (bytes 4..6) and inside the emoji.
    let a_byte = "citt".len() as u64;
    assert_eq!(
        buffer.apply(vec![Edit::insert(ByteOffset(a_byte + 1), "x")]),
        Err(BufferError::NotCharBoundary)
    );
    let emoji_byte = "città ".len() as u64;
    assert_eq!(
        buffer.apply(vec![Edit::replace(
            ByteOffset(emoji_byte),
            ByteOffset(emoji_byte + 2),
            "x"
        )]),
        Err(BufferError::NotCharBoundary)
    );
    // Overlapping batch.
    assert!(
        buffer
            .apply(vec![
                Edit::replace(ByteOffset(0), ByteOffset(3), "x"),
                Edit::replace(ByteOffset(2), ByteOffset(4), "y"),
            ])
            .is_err()
    );
    // Nothing was applied and no undo step was recorded.
    assert_eq!(buffer.text(), before);
    assert_eq!(buffer.undo_depth(), 0);
    assert!(!buffer.undo());
}

/// Letture a pezzi: in prestito dentro un pezzo, `None` a cavallo; byte,
/// scrittura in streaming e testo coincidono con la ricostruzione; la
/// digitazione consecutiva non moltiplica i pezzi.
#[test]
fn piece_reads_borrow_and_typing_merges_pieces() {
    let mut buffer = TextBuffer::from_bytes("abcdef\nghij\n".as_bytes().to_vec()).unwrap();
    buffer.set_undo_group_window(Duration::ZERO);
    for (at, c) in [(3u64, "X"), (4, "Y"), (5, "Z"), (6, "日")] {
        buffer.apply(vec![Edit::insert(ByteOffset(at), c)]).unwrap();
    }
    let text = buffer.text();
    assert_eq!(text, "abcXYZ日def\nghij\n");
    // Originale | inserimenti contigui fusi | originale.
    assert_eq!(buffer.piece_count(), 3);
    assert_eq!(buffer.borrow_range(0, 3), Some("abc"));
    assert_eq!(buffer.borrow_range(3, 9), Some("XYZ日"));
    assert_eq!(buffer.borrow_range(2, 4), None, "a cavallo di due pezzi");
    assert_eq!(buffer.borrow_range(6, 7), None, "dentro un carattere");
    assert_eq!(buffer.text_range(2, 4), "cX");
    for at in 0..text.len() as u64 {
        assert_eq!(buffer.byte_at(at), Some(text.as_bytes()[at as usize]));
    }
    assert_eq!(buffer.byte_at(text.len() as u64), None);
    let mut written = Vec::new();
    buffer.write_to(&mut written).unwrap();
    assert_eq!(written, text.as_bytes());
    // Undo/redo: la transazione appena applicata è leggibile.
    assert!(buffer.undo());
    assert_eq!(buffer.redo_top().unwrap().inverse[0].text, "");
    assert!(buffer.redo());
    assert_eq!(buffer.undo_top().unwrap().edits[0].text, "日");
    // Senza indice di righe il buffer continua a funzionare e lo ricostruisce.
    buffer.release_line_index();
    buffer
        .apply(vec![Edit::insert(ByteOffset(0), "\n")])
        .unwrap();
    assert_eq!(buffer.line_count(), 4);
}

#[test]
fn offset_conversions_match_text_without_materializing() {
    let mut buffer = TextBuffer::from_bytes("città 😀\r\nseconda riga\nterza".to_string()).unwrap();
    buffer
        .apply(vec![
            Edit::insert(ByteOffset(0), "X"),
            Edit::insert(ByteOffset(0), "α"),
        ])
        .unwrap();
    let text = buffer.text();
    for (char_index, (byte_index, _)) in text.char_indices().enumerate() {
        assert_eq!(
            buffer.byte_of_char(CharOffset(char_index as u64)).unwrap(),
            ByteOffset(byte_index as u64)
        );
        assert_eq!(
            buffer.char_of_byte(ByteOffset(byte_index as u64)).unwrap(),
            CharOffset(char_index as u64)
        );
        let utf16 = text[..byte_index]
            .chars()
            .map(|c| c.len_utf16() as u64)
            .sum();
        assert_eq!(
            buffer.utf16_of_byte(ByteOffset(byte_index as u64)).unwrap(),
            Utf16Offset(utf16)
        );
        let point = buffer.point_of_byte(ByteOffset(byte_index as u64)).unwrap();
        let prefix = &text[..byte_index];
        let expected_line = prefix.matches('\n').count() as u64;
        let expected_col = prefix
            .rsplit_once('\n')
            .map_or(prefix.len(), |(_, tail)| tail.len()) as u64;
        assert_eq!((point.line, point.column), (expected_line, expected_col));
    }
    let len = text.len() as u64;
    assert_eq!(
        buffer
            .byte_of_char(CharOffset(text.chars().count() as u64))
            .unwrap(),
        ByteOffset(len)
    );
    assert_eq!(
        buffer.char_of_byte(ByteOffset(len)).unwrap(),
        CharOffset(text.chars().count() as u64)
    );
    assert_eq!(
        buffer.utf16_of_byte(ByteOffset(len)).unwrap(),
        Utf16Offset(text.encode_utf16().count() as u64)
    );
    assert!(
        buffer
            .byte_of_char(CharOffset(text.chars().count() as u64 + 1))
            .is_err()
    );
}

#[test]
fn owned_text_is_shared_until_the_first_edit() {
    let mut buffer = TextBuffer::from_string("abc".to_string());
    let shared = buffer.shared_text().expect("testo posseduto condivisibile");
    assert_eq!(shared.as_str(), "abc");
    assert_eq!(std::sync::Arc::strong_count(&shared), 2);
    buffer
        .apply(vec![Edit::insert(ByteOffset(0), "x")])
        .unwrap();
    assert!(buffer.shared_text().is_none());
    assert_eq!(buffer.text(), "xabc");
}

#[test]
fn undo_history_is_bounded_by_bytes() {
    let mut buffer = frozen_buffer("");
    buffer.set_undo_group_window(Duration::ZERO);
    buffer.max_undo_bytes = 32;
    for _ in 0..10 {
        let len = buffer.len_bytes();
        buffer
            .apply(vec![Edit::insert(ByteOffset(len), "1234567890")])
            .unwrap();
    }
    assert_eq!(buffer.len_bytes(), 100);
    assert_eq!(buffer.undo.len(), 3, "tenuta solo la coda entro il budget");
    assert_eq!(buffer.undo_bytes, 30);
    assert!(buffer.undo());
    assert!(buffer.undo());
    assert!(buffer.undo());
    assert!(!buffer.undo());
    assert_eq!(buffer.len_bytes(), 70);
}

#[test]
fn edit_bytes_are_compacted_after_many_edits() {
    let mut buffer = TextBuffer::from_bytes("a".repeat(4096)).unwrap();
    buffer.set_undo_group_window(Duration::ZERO);
    for _ in 0..600 {
        let len = buffer.len_bytes();
        buffer
            .apply(vec![Edit::insert(ByteOffset(len), "x".repeat(4096))])
            .unwrap();
        let len = buffer.len_bytes();
        buffer
            .apply(vec![Edit::replace(
                ByteOffset(len - 4096),
                ByteOffset(len),
                "",
            )])
            .unwrap();
    }
    assert_eq!(buffer.text(), "a".repeat(4096));
    assert!(
        buffer.edit_bytes.len() < 2 * 1024 * 1024,
        "edit_bytes non compattati: {}",
        buffer.edit_bytes.len()
    );
}

/// Le modifiche rispetto al salvato, riapplicate al testo salvato, danno
/// il testo corrente: anche dopo salvataggi, annulla e ripeti.
#[test]
fn edits_since_saved_rebuild_the_current_text() {
    let mut buffer = TextBuffer::from_string("àbcdefghijklmnopqrstuvwxyz".repeat(8));
    let mut saved = buffer.text();
    assert_eq!(buffer.edits_since_saved(0), Some(Vec::new()));
    let mut seed = 7u64;
    let mut random = |limit: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) % limit.max(1)
    };
    for step in 0..400 {
        match random(10) {
            0 => {
                buffer.undo();
            }
            1 => {
                buffer.redo();
            }
            2 if step % 3 == 0 => {
                buffer.mark_saved();
                saved = buffer.text();
            }
            _ => {
                let text = buffer.text();
                let mut start = random(text.len() as u64 + 1) as usize;
                while !text.is_char_boundary(start) {
                    start -= 1;
                }
                let mut end = (start + random(9) as usize).min(text.len());
                while !text.is_char_boundary(end) {
                    end += 1;
                }
                let new = ["", "X", "éè", "lungo"][random(4) as usize];
                buffer
                    .apply(vec![Edit::replace(
                        ByteOffset(start as u64),
                        ByteOffset(end as u64),
                        new,
                    )])
                    .unwrap();
            }
        }
        let edits = buffer.edits_since_saved(usize::MAX).unwrap();
        let mut rebuilt = TextBuffer::from_string(saved.clone());
        if !edits.is_empty() {
            rebuilt.apply(edits).unwrap();
        }
        assert_eq!(rebuilt.text(), buffer.text(), "passo {step}");
    }
}

#[test]
fn edits_since_saved_respect_the_text_limit() {
    let mut buffer = TextBuffer::from_string("base".to_string());
    buffer
        .apply(vec![Edit::insert(ByteOffset(4), "0123456789")])
        .unwrap();
    assert!(buffer.edits_since_saved(9).is_none());
    assert_eq!(buffer.edits_since_saved(10).unwrap().len(), 1);
}
