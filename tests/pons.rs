//! Integration tests from Pascal Pons blog

mod common;
use common::*;

use connect4_engine::{DefaultBoard as Board, Solver};

const DATA_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/data/tests");

fn run_test_case(name: &str) {
    let path = format!("{DATA_DIR}/{name}");
    let cases = load_test_suite(path).unwrap();

    let mut solver = Solver::new();

    for case in cases {
        let mut board = Board::new();
        board.try_play_string(&case.opening_sequence).unwrap();

        let result = solver.evaluate(&board).unwrap();

        assert_eq!(result, case.expected_evaluation);
    }
}

#[test]
fn test_analyze_scores_winning_move() {
    let mut board = Board::new();
    board.try_play_string("dadada").unwrap();

    let winning_score = ((board.width() * board.height()) as i32 + 1 - board.half_turn()) / 2;

    let mut solver = Solver::new();
    assert_eq!(solver.analyze(&board).unwrap()[3], Some(winning_score));

    assert_eq!(solver.evaluate_weak(&board), Ok(1));
    solver.clear();
    let weak = solver.analyze_weak(&board).unwrap();
    assert_eq!(weak[3], Some(1));
    assert!(weak.iter().flatten().all(|score| score.abs() <= 1));
}

#[test]
fn test_easy_end_game_boards() {
    run_test_case("easy_end.test");
}

#[test]
fn test_easy_mid_game_boards() {
    run_test_case("easy_middle.test");
}

#[test]
fn test_easy_early_game_boards() {
    run_test_case("easy_early.test");
}

#[ignore]
#[test]
fn test_medium_mid_game_boards() {
    run_test_case("medium_middle.test");
}

#[ignore]
#[test]
fn test_medium_early_game_boards() {
    run_test_case("medium_early.test");
}

#[ignore]
#[test]
fn test_hard_early_game_boards() {
    run_test_case("hard_early.test");
}
