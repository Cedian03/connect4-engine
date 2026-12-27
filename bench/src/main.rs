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

const USAGE: &str = "usage: bench [--book] [--suite NAME]... [--limit N] [--repeat N] [--tsv]";

struct Args {
    use_book: bool,
    suites: Vec<String>,
    limit: usize,
    repeat: usize,
    tsv: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut parsed = Args {
        use_book: false,
        suites: Vec::new(),
        limit: usize::MAX,
        repeat: 1,
        tsv: false,
    };

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} needs a value"));
        let count = |text: String| match text.parse::<usize>() {
            Ok(n) if n > 0 => Ok(n),
            _ => Err(format!("expected a positive number, got {text}")),
        };

        match arg.as_str() {
            "--book" => parsed.use_book = true,
            "--tsv" => parsed.tsv = true,
            "--suite" => {
                let suite = value()?;
                if !BENCHMARKS.contains(&suite.as_str()) {
                    return Err(format!("unknown suite {suite}; known: {BENCHMARKS:?}"));
                }
                parsed.suites.push(suite);
            }
            "--limit" => parsed.limit = count(value()?)?,
            "--repeat" => parsed.repeat = count(value()?)?,
            _ => return Err(format!("unknown argument {arg}")),
        }
    }

    if parsed.suites.is_empty() {
        parsed.suites = BENCHMARKS.iter().map(|&suite| suite.to_owned()).collect();
    }

    Ok(parsed)
}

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
    let args = parse_args().unwrap_or_else(|error| {
        eprintln!("{error}\n{USAGE}");
        std::process::exit(2);
    });

    let mut solver = Solver::default();
    if args.use_book {
        let book_path = format!("{}/../data/opening.book", env!("CARGO_MANIFEST_DIR"));
        let book = OpeningBook::open(&book_path)
            .unwrap_or_else(|error| panic!("failed to open {book_path}: {error}"));
        solver = solver.with_book(book);
    }

    if args.tsv {
        println!("suite\trun\tpositions\ttotal_ns\ttotal_nodes");
    } else {
        if args.use_book {
            println!("Using opening book");
        }
        println!("| suite         | avg time     |  avg pos     | avg pos/sec  |");
        println!("|---------------+--------------+--------------+--------------|");
    }

    for suite in &args.suites {
        let path = format!(
            "{}/../data/tests/{}.test",
            env!("CARGO_MANIFEST_DIR"),
            suite
        );

        let mut cases = load_test_suite(path).unwrap();
        cases.truncate(args.limit);

        let n = cases.len();

        for run in 0..args.repeat {
            // Also writes every table page, so page faults stay out of the timings.
            solver.clear();

            let mut total_time = Duration::ZERO;

            for case in &cases {
                let mut board = Board::default();
                board.try_play_string(&case.opening_sequence).unwrap();

                let start = Instant::now();
                let evaluation = solver.evaluate(&board).unwrap();
                total_time += start.elapsed();

                assert_eq!(evaluation, case.expected_evaluation);
            }

            let total_searched = solver.searched();

            if args.tsv {
                println!(
                    "{suite}\t{run}\t{n}\t{}\t{total_searched}",
                    total_time.as_nanos()
                );
            } else {
                let avg_time = total_time / n as u32;
                let avg_searched = total_searched / n as u64;
                let avg_searched_per_sec = avg_searched as f32 / avg_time.as_secs_f32();

                println!(
                    "| {suite:>13} | {avg_time:>12.1?} | {avg_searched:>12} | {avg_searched_per_sec:>12} |"
                )
            }
        }
    }
}
