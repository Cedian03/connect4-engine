use connect4_engine::{AsBitBoard, BitMask, BitMaskOps, Board, DefaultBoard, Disk, Error, Solver};

fn generic_board_size<const W: usize, const H: usize>(board: &Board<W, H>) -> (usize, usize)
where
    Board<W, H>: AsBitBoard,
{
    (board.width(), board.height())
}

fn generic_solver<const W: usize, const H: usize>() -> Solver<W, H>
where
    Board<W, H>: AsBitBoard,
{
    Solver::new()
}

#[test]
fn test_generic_board_bounds_are_nameable() {
    let board = DefaultBoard::new();
    assert_eq!(generic_board_size(&board), (7, 6));

    let mask: BitMask<7, 6> = 1u8.into();
    assert!(mask.is_not_zero());

    let _solver: Solver<7, 6> = generic_solver();
}

#[test]
fn test_solver_rejects_won_board() {
    let mut board = DefaultBoard::new();
    board.try_play_string("dadadad").unwrap();
    assert_eq!(board.winner(), Some(Disk::X));

    let mut solver = Solver::new();
    assert_eq!(solver.evaluate(&board), Err(Error::PositionAlreadyWon));
    assert_eq!(solver.evaluate_weak(&board), Err(Error::PositionAlreadyWon));
    assert_eq!(solver.analyze(&board), Err(Error::PositionAlreadyWon));
    assert_eq!(solver.analyze_weak(&board), Err(Error::PositionAlreadyWon));
}

#[test]
fn test_reset_searched_resets_counter() {
    let mut board = DefaultBoard::new();
    board
        .try_play_string("BBEBEGFBECDFBBDDAAAEFCCFECDCFGACEADDA")
        .unwrap();

    let mut solver = Solver::new();
    assert_eq!(solver.evaluate(&board), Ok(-1));
    assert!(solver.searched() > 0);

    solver.reset_searched();
    assert_eq!(solver.searched(), 0);
    assert_eq!(solver.evaluate(&board), Ok(-1));
    assert!(solver.searched() > 0);
}

#[test]
fn test_solver_debug_is_compact() {
    let solver = Solver::<7, 6>::new();
    let debug = format!("{solver:?}");
    assert!(debug.len() < 256, "debug output too large: {debug}");
    assert!(debug.contains("Solver"));
}
