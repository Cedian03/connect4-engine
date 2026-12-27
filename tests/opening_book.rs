use std::path::PathBuf;
use std::sync::OnceLock;

use connect4_engine::{BookError, BookFormatError, DefaultBoard as Board, OpeningBook, Solver};

const BOOK_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/data/opening.book");

fn board_from(opening: &str) -> Board {
    let mut board = Board::new();
    board.try_play_string(opening).unwrap();
    board
}

fn open_book() -> Option<&'static OpeningBook<7, 6>> {
    static BOOK: OnceLock<Option<OpeningBook<7, 6>>> = OnceLock::new();
    BOOK.get_or_init(|| {
        std::path::Path::new(BOOK_PATH)
            .exists()
            .then(|| OpeningBook::open(BOOK_PATH).unwrap())
    })
    .as_ref()
}

#[test]
fn test_opening_book_lookups_use_full_key_for_index() {
    let Some(book) = open_book() else { return };
    assert_eq!(book.depth(), 14);

    assert_eq!(book.get(&board_from("")), Some(1));
    assert_eq!(book.get(&board_from("d")), Some(-1));
    assert_eq!(book.get(&board_from("da")), Some(4));
    assert_eq!(book.get(&board_from("dad")), Some(-4));
    assert_eq!(book.get(&board_from("dada")), Some(11));
    assert_eq!(book.get(&board_from("ddd")), Some(-1));
}

#[test]
fn test_solver_uses_decoded_opening_book_score() {
    let book = OpeningBook::open(BOOK_PATH).unwrap();
    let mut solver = Solver::new().with_book(book);

    let board = board_from("CBAFDFBE");
    assert_eq!(solver.evaluate(&board), Ok(11));
    assert!(solver.searched() <= 2);
}

#[test]
fn test_opening_book_debug_is_compact() {
    let Some(book) = open_book() else { return };
    let debug = format!("{book:?}");
    assert!(debug.len() < 256, "debug output too large: {debug}");
    assert!(debug.contains("OpeningBook"));
}

#[test]
fn test_opening_book_lookups_are_symmetric() {
    let Some(book) = open_book() else { return };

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
    assert!(matches!(
        OpeningBook::<7, 6>::open(&path),
        Err(BookError::InvalidFormat(
            BookFormatError::FileTooSmall { .. }
        ))
    ));
    let _ = std::fs::remove_file(path);
}

#[test]
fn test_open_rejects_truncated_book() {
    let path = write_temp_book("truncated", &[7, 6, 14, 1, 1, 24]);
    assert!(matches!(
        OpeningBook::<7, 6>::open(&path),
        Err(BookError::InvalidFormat(
            BookFormatError::FileTooSmall { .. }
        ))
    ));
    let _ = std::fs::remove_file(path);
}

#[test]
fn test_open_rejects_mismatched_board_dimensions() {
    let path = write_temp_book("width", &[6, 6, 14, 1, 1, 24]);
    assert!(matches!(
        OpeningBook::<7, 6>::open(&path),
        Err(BookError::InvalidFormat(BookFormatError::WidthMismatch {
            expected: 7,
            found: 6
        }))
    ));
    let _ = std::fs::remove_file(path);
}

#[test]
fn test_open_rejects_even_table_size() {
    let path = write_temp_book("even-table", &[7, 6, 0, 1, 1, 1, 0, 0, 0, 0]);
    assert!(matches!(
        OpeningBook::<7, 6>::open(&path),
        Err(BookError::InvalidFormat(
            BookFormatError::InvalidTableLogSize(1)
        ))
    ));
    let _ = std::fs::remove_file(path);
}

#[test]
fn test_open_rejects_file_size_mismatch() {
    let mut bytes = vec![7, 6, 0, 1, 1, 4];
    bytes.extend_from_slice(&[0; 32]);
    let path = write_temp_book("file-size", &bytes);
    assert!(matches!(
        OpeningBook::<7, 6>::open(&path),
        Err(BookError::InvalidFormat(
            BookFormatError::FileSizeMismatch {
                expected: 40,
                found: 38
            }
        ))
    ));
    let _ = std::fs::remove_file(path);
}

#[test]
fn test_open_rejects_key_range_larger_than_table() {
    let mut bytes = vec![7, 6, 42, 1, 1, 4];
    bytes.extend_from_slice(&[0; 34]);
    let path = write_temp_book("key-range", &bytes);
    assert!(matches!(
        OpeningBook::<7, 6>::open(&path),
        Err(BookError::InvalidFormat(
            BookFormatError::InvalidKeyRange { .. }
        ))
    ));
    let _ = std::fs::remove_file(path);
}

#[test]
fn test_open_missing_file_returns_error() {
    let path = std::env::temp_dir().join(format!(
        "connect4-engine-missing-{}.book",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    assert!(matches!(
        OpeningBook::<7, 6>::open(&path),
        Err(BookError::Io(_))
    ));
}

#[test]
fn test_opening_book_returns_none_past_depth() {
    let Some(book) = open_book() else { return };
    let board = board_from("BBEBEGFBECDFBBDDAAAEFCCFECDCFGACEADDA");

    assert!(board.half_turn() > book.depth() as i32);
    assert_eq!(book.get(&board), None);
}
