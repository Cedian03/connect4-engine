# Connect 4 Engine

Rust Connect 4 solver based on [Pascal Pons' Connect 4 solver](https://github.com/PascalPons/connect4).

It uses a bitboard position representation, negamax with alpha-beta pruning, a transposition table, and an opening book.

## Usage

```rust
use connect4_engine::{DefaultBoard, Solver};

let mut board = DefaultBoard::new();
board.try_play_string("d").unwrap();

let mut solver = Solver::new();
let score = solver.evaluate(&board).unwrap();
```

Examples:

```bash
cargo run --example cli_eval --release -- "d"
cargo run --example cli_game --release
```

## Board Sizes

The standard Connect 4 board is 7 columns by 6 rows (`7x6`, 42 cells), exposed as `DefaultBoard`. Common variants include `5x4`, `6x5`, `8x7`, `8x8`, `9x7`, and `10x7`.

Supported boards use `Board<W, H>` and `Solver<W, H>` with:

- `W >= 4` columns and `H >= 4` rows, so all four-in-a-row directions are possible.
- `W * (H + 1) <= 128`, imposed by the bitboard layout and storage width.

This gives 157 board shapes: width up to 25, height up to 31, and at most 124 cells (`4x31`).

## Performance

Default builds target baseline x86-64. For local builds on x86-64, `RUSTFLAGS="-C target-cpu=native" cargo build --release` enables POPCNT (and other host CPU features), ~9–10% faster. Native binaries are tied to the build CPU; use `-C target-feature=+popcnt` if sharing across machines.

## License

This project is licensed under the GNU Affero General Public License v3.0 or later (AGPL-3.0-or-later). See [LICENSE](LICENSE).

It is derived from Pascal Pons' Connect 4 solver, which is also licensed under AGPL-3.0-or-later. Test suites and the bundled opening book originate from that project.
