# AGENTS.md

Rust port of Pascal Pons' Connect 4 solver (AGPL-3.0-or-later, see `LICENSE`). Library crate plus `bench` workspace member.

## Commands

- Format: `cargo fmt --check`
- Lint: `cargo clippy --workspace --all-targets --release -- -D warnings`
- Test: `cargo test --release` (medium/hard Pons suites are `#[ignore]`)
- Bench: `cargo run --package bench --release [-- --book]`

CI runs format, lint, and tests (`.github/workflows/ci.yml`).

## Repo-specific rules

- Keep the internal `BitBoard` core and public `Board` state API separate.
- Solver methods require a board with no existing alignment. `Board::play` rejects out-of-bounds, full, and game-over positions; sequence methods are transactional.
- Public items need docs (`#![warn(missing_docs)]`).
- Test suites live in `data/tests/`. `data/opening.book` (~33 MB) is needed for book tests; do not include it in a published crate package.
- Opening book loading validates depth, file size, `u128` key range, and CRT range. `key_3` uses checked arithmetic.
- 7x6 transposition-table keys are CRT-safe; larger boards can exceed the current `u32` partial-key range (documented limitation).
- Keep AGPL attribution and license metadata when editing README or Cargo metadata.
