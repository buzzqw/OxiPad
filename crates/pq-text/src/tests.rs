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
