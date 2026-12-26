use connect4_engine::{DefaultBoard as Board, Error};

#[test]
fn test_play_out_of_bounds_returns_error() {
    let mut board = Board::new();
    assert!(matches!(board.play(7), Err(Error::ColumnOutOfBounds(7))));
    assert!(board.is_empty());
}

#[test]
fn test_play_full_column_returns_error() {
    let mut board = Board::new();
    for _ in 0..board.height() {
        board.play(0).unwrap();
    }
    assert!(matches!(board.play(0), Err(Error::ColumnIsFull(0))));
}

#[test]
fn test_try_play_string_out_of_bounds_returns_error_without_mutating() {
    let mut board = Board::new();
    assert!(matches!(
        board.try_play_string("ah"),
        Err(Error::InvalidColumn('h'))
    ));
    assert!(board.is_empty());
}

#[test]
fn test_can_play_column_out_of_bounds_is_false() {
    assert!(!Board::new().can_play_column(7));
}
