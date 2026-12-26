use std::path::PathBuf;

use connect4_engine::{DefaultBoard as Board, OpeningBook};

const BOOK_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/data/opening.book");

fn board_from(opening: &str) -> Board {
    let mut board = Board::new();
    board.try_play_string(opening).unwrap();
    board
}

#[test]
fn test_opening_book_lookups_use_full_key_for_index() {
    let book = OpeningBook::open(BOOK_PATH).unwrap();
    assert_eq!(book.depth(), 14);

    assert_eq!(book.get(&board_from("")), Some(20));
    assert_eq!(book.get(&board_from("d")), Some(18));
    assert_eq!(book.get(&board_from("da")), Some(23));
    assert_eq!(book.get(&board_from("dad")), Some(15));
    assert_eq!(book.get(&board_from("dada")), Some(30));
    assert_eq!(book.get(&board_from("ddd")), Some(18));
}

#[test]
fn test_opening_book_debug_is_compact() {
    let book = OpeningBook::<7, 6>::open(BOOK_PATH).unwrap();
    let debug = format!("{book:?}");
    assert!(debug.len() < 256, "debug output too large: {debug}");
    assert!(debug.contains("OpeningBook"));
}

#[test]
fn test_opening_book_lookups_are_symmetric() {
    let book = OpeningBook::open(BOOK_PATH).unwrap();

    assert_eq!(book.get(&board_from("dad")), book.get(&board_from("dgd")));
}

fn write_temp_book(name: &str, bytes: &[u8]) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "connect4-engine-{name}-{}.book",
        std::process::id()
    ));
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn test_open_rejects_header_with_oversized_table() {
    let path = write_temp_book("oversized", &[7, 6, 14, 1, 1, 40]);
    assert!(OpeningBook::<7, 6>::open(&path).is_err());
    let _ = std::fs::remove_file(path);
}

#[test]
fn test_open_rejects_truncated_book() {
    let path = write_temp_book("truncated", &[7, 6, 14, 1, 1, 24]);
    assert!(OpeningBook::<7, 6>::open(&path).is_err());
    let _ = std::fs::remove_file(path);
}
