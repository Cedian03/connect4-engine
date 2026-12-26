use connect4_engine::{DefaultBoard as Board, Disk, Error};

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

#[test]
fn test_new_board_has_no_winner() {
    let board = Board::new();
    assert_eq!(board.winner(), None);
    assert!(!board.game_over());
    assert!(!board.is_full());
    assert!(!board.is_winning_move(3));
}

#[test]
fn test_winning_move_and_terminal_state() {
    let mut board = Board::new();
    board.try_play_string("dadada").unwrap();
    assert_eq!(board.winner(), None);
    assert!(!board.game_over());
    assert!(board.is_winning_move(3));
    assert!(!board.is_winning_move(0));
    assert!(!board.is_winning_move(7));

    let (_, did_win) = board.play(3).unwrap();
    assert!(did_win);
    assert_eq!(board.winner(), Some(Disk::X));
    assert!(board.game_over());
    assert!(!board.is_full());
    assert!(!board.is_winning_move(0));

    assert!(matches!(board.play(0), Err(Error::GameOver)));
}

#[test]
fn test_opponent_can_win() {
    let mut board = Board::new();
    board.try_play_string("abababdb").unwrap();
    assert_eq!(board.winner(), Some(Disk::O));
    assert!(board.game_over());
}

#[test]
fn test_sequence_stops_after_winning_move() {
    let mut board = Board::new();
    assert!(matches!(
        board.try_play_string("dadadada"),
        Err(Error::GameOver)
    ));
    assert_eq!(board.winner(), Some(Disk::X));
}
