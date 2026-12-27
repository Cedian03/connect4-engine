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
- Opening book loading validates depth, file size, `u128` key range, and CRT range. `key_3` uses checked arithmetic.
- 7x6 transposition-table keys are CRT-safe; larger boards can exceed the current `u32` partial-key range (documented limitation).
- Keep AGPL attribution and license metadata when editing README or Cargo metadata.
