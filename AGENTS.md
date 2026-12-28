# AGENTS.md

Rust port of Pascal Pons' Connect 4 solver (AGPL-3.0-or-later, see `LICENSE`). Library crate plus `bench` workspace member.

## Commands

- Format: `cargo fmt --check`
- Lint: `cargo clippy --workspace --all-targets --release -- -D warnings`
- Test: `cargo test --release` (medium/hard Pons suites are `#[ignore]`)
- Bench: `RUSTFLAGS="-C target-cpu=native" cargo build --release --package bench` (local x86_64; use same flags for baseline and candidates; ~9–10% faster via POPCNT)
- Compare: `uv run scripts/bench_compare.py base=PATH cand=PATH`

CI runs format, lint, and tests (`.github/workflows/ci.yml`).

## Benchmarking

- Build `bench`, then copy the binary out of `target/` before you change the code. The copies are what you compare.
- Use `scripts/bench_compare.py`. Do not write a new runner. If it lacks a feature, add the feature.
- Measure one at a time. The script holds a machine-wide lock; do not time binaries outside it.
- The lock does not stop builds or tests. They also add noise, so avoid them on this machine while a measurement runs.
- A time difference inside the A/A noise is "no result". Do not report it as a gain or a loss.
- Report node counts and time separately.

## Repo-specific rules

- Keep the internal `BitBoard` core and public `Board` state API separate.
- Solver methods require a board with no existing alignment. `Board::play` rejects out-of-bounds, full, and game-over positions; sequence methods are transactional.
- Public items need docs (`#![warn(missing_docs)]`).
- Test suites live in `data/tests/`. `data/opening.book` (~33 MB) is needed for book tests; do not include it in a published crate package.
- Opening book loading validates depth, file size, `u128` key range, and CRT range. Validated book keys fit in `u64`; the generic checked base-3 helper (`key_3<T>`) keeps checked arithmetic for any target width used by book lookups or tests.
- Solver transposition-table entries store the full board key sized to the board bitmask: the smallest primitive up to `u64` for boards up to 64 key bits, and `u128` for wider boards. Do not truncate wide keys.
- `PlyTable::new(log_size)` sizes each ply partition from `log_size`; the total is about `(W * H - 2) * 2^log_size` entries.
- Solver tables live in `src/solver/ply_table.rs`; shared entry and prime-size helpers live in `src/solver/table.rs`; the book table lives in `src/solver/opening_book.rs`.
- Keep AGPL attribution and license metadata when editing README or Cargo metadata.
