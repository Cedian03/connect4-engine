# Connect 4 Engine

Rust Connect 4 solver based on [Pascal Pons' Connect 4 solver](https://github.com/PascalPons/connect4).

It uses a bitboard position representation, negamax with alpha-beta pruning, a transposition table, and an opening book.

## Usage

```rust
use connect4_engine::{DefaultBoard, Solver};

let mut board = DefaultBoard::new();
board.try_play_string("d").unwrap();

let mut solver = Solver::new();
let score = solver.evaluate(&board);
```

Examples:

```bash
cargo run --example cli_eval --release -- "d"
cargo run --example cli_game --release
```

## License

This project is licensed under the GNU Affero General Public License v3.0 or later (AGPL-3.0-or-later). See [LICENSE](LICENSE).

It is derived from Pascal Pons' Connect 4 solver, which is also licensed under AGPL-3.0-or-later. Test suites and the bundled opening book originate from that project.
