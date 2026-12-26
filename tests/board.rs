use std::collections::HashSet;

use connect4_engine::{DefaultBoard as Board, Disk, Error};

const EMPTY_BOARD: Board = Board::new();

#[test]
fn test_const_new_and_board_equality() {
    let empty = Board::new();
    assert_eq!(empty, EMPTY_BOARD);

    let mut played = Board::new();
    played.play(3).unwrap();
    assert_ne!(played, empty);

    let mut same = Board::new();
    same.play(3).unwrap();
    assert_eq!(played, same);
}

#[test]
fn test_display_disk_to_play_and_turn() {
    let mut board = Board::new();
    assert_eq!(board.disk_to_play(), Disk::X);
    assert_eq!(board.turn(), 0);

    board.play(3).unwrap();
    assert_eq!(board.disk_to_play(), Disk::O);
    assert_eq!(board.turn(), 0);

    board.play(3).unwrap();
    assert_eq!(board.disk_to_play(), Disk::X);
    assert_eq!(board.turn(), 1);
    assert_eq!(
        format!("{board}"),
        ". . . . . . .\n. . . . . . .\n. . . . . . .\n. . . . . . .\n. . . O . . .\n. . . X . . ."
    );
}

#[test]
fn test_disk_hash_and_order() {
    let mut disks = HashSet::new();
    disks.insert(Disk::X);
    disks.insert(Disk::O);
    assert!(disks.contains(&Disk::X));
    assert!(disks.contains(&Disk::O));
    assert!(Disk::X < Disk::O);
}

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
fn test_try_play_sequence_is_transactional() {
    let mut board = Board::new();
    for _ in 0..board.height() {
        board.play(0).unwrap();
    }
    let before = format!("{board}");

    assert!(matches!(
        board.try_play_sequence([1, 0]),
        Err(Error::ColumnIsFull(0))
    ));
    assert_eq!(format!("{board}"), before);

    assert!(matches!(
        board.try_play_string("ba"),
        Err(Error::ColumnIsFull(0))
    ));
    assert_eq!(format!("{board}"), before);

    board.try_play_sequence([1, 2]).unwrap();
    assert_eq!(board.half_turn(), 8);

    let mut fresh = Board::new();
    assert!(matches!(
        fresh.try_play_sequence([1, 7]),
        Err(Error::ColumnOutOfBounds(7))
    ));
    assert!(fresh.is_empty());
}

#[test]
fn test_sequence_stops_after_winning_move() {
    let mut board = Board::new();
    assert!(matches!(
        board.try_play_string("dadadada"),
        Err(Error::GameOver)
    ));
    assert!(board.is_empty());

    board.try_play_string("dadadad").unwrap();
    assert_eq!(board.winner(), Some(Disk::X));
}
