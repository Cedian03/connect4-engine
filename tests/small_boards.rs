use connect4_engine::{Board, Disk, Error, Solver};

#[test]
fn test_4x4_full_board_draw() {
    let mut board = Board::<4, 4>::new();
    board.try_play_string("aaaabbbbcccdddcd").unwrap();

    assert_eq!(board.half_turn(), 16);
    assert!(board.is_full());
    assert!(board.game_over());
    assert_eq!(board.winner(), None);
    assert_eq!(board.play(0), Err(Error::GameOver));

    let mut solver = Solver::<4, 4>::new();
    assert_eq!(solver.evaluate(&board), Ok(0));
}

#[test]
fn test_4x4_winning_move_evaluation() {
    let mut board = Board::<4, 4>::new();
    board.try_play_string("ababab").unwrap();

    assert!(board.is_winning_move(0));
    assert_eq!(board.disk_to_play(), Disk::X);

    let mut solver = Solver::<4, 4>::new();
    assert_eq!(solver.evaluate(&board), Ok(5));
    assert_eq!(solver.analyze(&board).unwrap()[0], Some(5));
}

#[test]
fn test_4x4_vertical_win_detection() {
    let mut board = Board::<4, 4>::new();
    board.try_play_string("ababab").unwrap();

    assert_eq!(board.winner(), None);
    assert!(board.is_winning_move(0));

    let (row, did_win) = board.play(0).unwrap();
    assert_eq!(row, 3);
    assert!(did_win);
    assert_eq!(board.winner(), Some(Disk::X));
}
