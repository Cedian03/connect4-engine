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
fn test_opening_book_lookups_are_symmetric() {
    let book = OpeningBook::open(BOOK_PATH).unwrap();

    assert_eq!(book.get(&board_from("dad")), book.get(&board_from("dgd")));
}
