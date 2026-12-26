use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::time::{Duration, Instant};

use connect4_engine::{DefaultBoard as Board, OpeningBook, Solver};

const BENCHMARKS: &[&str] = &[
    "easy_end",
    "easy_middle",
    "easy_early",
    "medium_middle",
    "medium_early",
    "hard_early",
];

struct TestCase {
    opening_sequence: String,
    expected_evaluation: i32,
}

fn load_test_suite<P: AsRef<Path>>(path: P) -> Result<Vec<TestCase>, Box<dyn std::error::Error>> {
    let reader = BufReader::new(File::open(path)?);

    reader
        .lines()
        .map(|line| {
            let line = line?;
            let mut parts = line.split_ascii_whitespace();
            let opening_sequence = parts.next().unwrap().to_owned();
            let expected_evaluation = parts.next().unwrap().parse().unwrap();

            Ok(TestCase {
                opening_sequence,
                expected_evaluation,
            })
        })
        .collect()
}

fn main() {
    let use_book = std::env::args().any(|arg| arg == "--book");
    let mut solver = Solver::default();
    if use_book {
        let book_path = format!("{}/../data/opening.book", env!("CARGO_MANIFEST_DIR"));
        let book = OpeningBook::open(&book_path)
            .unwrap_or_else(|error| panic!("failed to open {book_path}: {error}"));
        solver = solver.with_book(book);
    }

    if use_book {
        println!("Using opening book");
    }
    println!("| suite         | avg time     |  avg pos     | avg pos/sec  |");
    println!("|---------------+--------------+--------------+--------------|");

    for suite in BENCHMARKS {
        let path = format!(
            "{}/../data/tests/{}.test",
            env!("CARGO_MANIFEST_DIR"),
            suite
        );

        let cases = load_test_suite(path).unwrap();

        let mut total_time = Duration::ZERO;
        let mut total_searched = 0;

        let n = cases.len();

        for case in cases {
            let mut board = Board::default();
            board.try_play_string(&case.opening_sequence).unwrap();

            let before = solver.searched();
            let start = Instant::now();
            let evaluation = solver.evaluate(&board);
            let elapsed = start.elapsed();

            assert_eq!(evaluation, case.expected_evaluation);

            total_time += elapsed;
            total_searched += solver.searched() - before;
        }

        let avg_time = total_time / n as u32;
        let avg_searched = total_searched / n as u64;
        let avg_searched_per_sec = avg_searched as f32 / avg_time.as_secs_f32();

        println!(
            "| {suite:>13} | {avg_time:>12.1?} | {avg_searched:>12} | {avg_searched_per_sec:>12} |"
        )
    }
}
