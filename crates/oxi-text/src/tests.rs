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
fn random_edits_undo_redo_match_a_string_model() {
    let original = "αβγ\nhello 😀 world\nfine";
    let mut buffer = TextBuffer::from_bytes(original).unwrap();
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
