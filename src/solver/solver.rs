use std::fmt;

use num_traits::{PrimInt, Zero};

use super::{transposition_table::PlyTable, OpeningBook};
use crate::board::{magic::*, BitBoard, Board};

/// Connect 4 solver for `W`x`H` boards using negamax, alpha-beta pruning, and
/// a transposition table.
pub struct Solver<const W: usize = 7, const H: usize = 6> {
    table: PlyTable<W, H>,
    book: Option<OpeningBook<W, H>>,
    searched: u64,
}

impl<const W: usize, const H: usize> fmt::Debug for Solver<W, H>
where
    Board<W, H>: AsBitBoard,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Solver")
            .field("searched", &self.searched)
            .field("book_depth", &self.book.as_ref().map(|book| book.depth()))
            .field("table", &self.table)
            .finish()
    }
}

impl<const W: usize, const H: usize> Solver<W, H> {
    const TABLE_LOG_SIZE: usize = 24;

    const MAX_DEPTH: i32 = (W * H) as i32;
    pub(crate) const MIN_SCORE: i32 = -Self::MAX_DEPTH / 2 + 3;
    const MAX_SCORE: i32 = (Self::MAX_DEPTH + 1) / 2 - 3;

    const COLUMN_ORDER: [usize; W] = Self::column_order();

    /// Creates a solver with an empty transposition table and no opening book.
    pub fn new() -> Self {
        Self::default()
    }

    /// Attaches an opening book to this solver.
    pub fn with_book(mut self, book: OpeningBook<W, H>) -> Self {
        self.book = Some(book);
        self
    }

    /// Returns the number of nodes searched since creation or the last reset.
    pub fn searched(&self) -> u64 {
        self.searched
    }

    /// Resets the search node counter without clearing the transposition table.
    pub fn reset_searched(&mut self) {
        self.searched = 0;
    }

    /// Clears the transposition table and resets the search node counter.
    pub fn clear(&mut self) {
        self.table.clear();
        self.reset_searched();
    }

    const fn column_order() -> [usize; W] {
        let mut order = [0; W];

        let mut i = 0;
        while i < W {
            order[i] = match i % 2 {
                0 => W / 2 + (i / 2),
                1 => W / 2 - (i / 2 + 1),
                _ => unreachable!(),
            };

            i += 1;
        }

        order
    }
}

impl<const W: usize, const H: usize> Solver<W, H>
where
    Board<W, H>: AsBitBoard,
{
    /// Scores every playable column from the side-to-move's perspective.
    ///
    /// `None` marks a full column. `board` must not already contain an
    /// alignment for either player.
    pub fn analyze(&mut self, board: &Board<W, H>) -> [Option<i32>; W] {
        self.analyze_inner(board.bitboard(), false)
    }

    /// Weak variant of [`Self::analyze`] that resolves outcome signs instead
    /// of exact distance-to-win scores.
    ///
    /// `board` must not already contain an alignment for either player.
    pub fn analyze_weak(&mut self, board: &Board<W, H>) -> [Option<i32>; W] {
        self.analyze_inner(board.bitboard(), true)
    }

    fn analyze_inner(&mut self, board: &BitBoard<W, H>, weak: bool) -> [Option<i32>; W] {
        debug_assert!(!board.has_any_alignment());
        let mut evals = [None; W];
        for (col, slot) in evals.iter_mut().enumerate() {
            if board.can_play_column(col) {
                if board.is_winning_column(col) {
                    *slot = Some((Self::MAX_DEPTH + 1 - board.half_turn()) / 2);
                } else {
                    let mut new_board = *board;
                    new_board.play_column(col);
                    let eval = if weak {
                        self.evaluate_weak_position(&new_board)
                    } else {
                        self.evaluate_position(&new_board)
                    };
                    *slot = Some(-eval);
                }
            }
        }

        evals
    }

    /// Returns the exact score for `board` from the side-to-move's perspective.
    ///
    /// Positive scores are wins for the side to move, zero is a draw, and
    /// negative scores are losses. Larger magnitudes mean faster wins.
    ///
    /// `board` must not already contain an alignment for either player.
    pub fn evaluate(&mut self, board: &Board<W, H>) -> i32 {
        self.evaluate_position(board.bitboard())
    }

    fn evaluate_position(&mut self, board: &BitBoard<W, H>) -> i32 {
        debug_assert!(!board.has_any_alignment());
        if board.can_win_next() {
            return (Self::MAX_DEPTH + 1 - board.half_turn()) / 2;
        }

        let min = -(Self::MAX_DEPTH - board.half_turn()) / 2;
        let max = (Self::MAX_DEPTH + 1 - board.half_turn()) / 2;

        self.resolve(board, min, max)
    }

    /// Weak variant of [`Self::evaluate`] that resolves only the outcome sign.
    ///
    /// `board` must not already contain an alignment for either player.
    pub fn evaluate_weak(&mut self, board: &Board<W, H>) -> i32 {
        self.evaluate_weak_position(board.bitboard())
    }

    fn evaluate_weak_position(&mut self, board: &BitBoard<W, H>) -> i32 {
        debug_assert!(!board.has_any_alignment());
        if board.can_win_next() {
            return 1;
        }

        self.resolve(board, -1, 1)
    }

    fn resolve(&mut self, board: &BitBoard<W, H>, mut min: i32, mut max: i32) -> i32 {
        let key = board.key();
        let half_turn = board.half_turn();
        let table_index = if half_turn < Self::MAX_DEPTH - 2 {
            self.table.index(key, half_turn as usize)
        } else {
            0
        };
        while min < max {
            let mut med = min + (max - min) / 2;
            if med <= 0 && min / 2 < med {
                med = min / 2
            } else if med >= 0 && max / 2 > med {
                med = max / 2
            }

            let r = self.negamax(board, key, table_index, med, med + 1);

            if r <= med {
                max = r
            } else {
                min = r
            }
        }

        min
    }

    fn negamax(
        &mut self,
        board: &BitBoard<W, H>,
        key: BitMask<W, H>,
        table_index: usize,
        mut alpha: i32,
        mut beta: i32,
    ) -> i32 {
        debug_assert!(alpha < beta);
        debug_assert!(!board.can_win_next());

        self.searched += 1;

        let half_turn = board.half_turn();
        let ply = half_turn as usize;
        let has_table = half_turn < Self::MAX_DEPTH - 2;
        if has_table {
            debug_assert_eq!(self.table.index(key, ply), table_index);
            self.table.prefetch_index(ply, table_index);
        }

        let possible = board.possible_non_losing_moves();
        if possible.is_zero() {
            return -(Self::MAX_DEPTH - half_turn) / 2;
        }

        if half_turn >= Self::MAX_DEPTH - 2 {
            return 0;
        }

        let mut min = -(Self::MAX_DEPTH - 2 - half_turn) / 2;
        if alpha < min {
            alpha = min;
            if alpha >= beta {
                return alpha;
            }
        }

        let mut max = (Self::MAX_DEPTH - 1 - half_turn) / 2;
        if beta > max {
            beta = max;
            if alpha >= beta {
                return beta;
            }
        }

        if let Some(book) = &self.book {
            if let Some(val) = book.get_position(board) {
                return val;
            }
        }

        if let Some(val) = self.table.get_index(key, ply, table_index) {
            if val > Self::MAX_SCORE - Self::MIN_SCORE + 1 {
                min = val + 2 * Self::MIN_SCORE - Self::MAX_SCORE - 2;
                if alpha < min {
                    alpha = min;
                    if alpha >= beta {
                        return alpha;
                    }
                }
            } else {
                max = val + Self::MIN_SCORE - 1;
                if beta > max {
                    beta = max;
                    if alpha >= beta {
                        return beta;
                    }
                }
            }
        }

        let zero = BitMask::<W, H>::default();
        let mut child_entries: [(BitMask<W, H>, BitMask<W, H>, usize); W] = [(zero, zero, 0); W];
        for (col, slot) in child_entries.iter_mut().enumerate() {
            let mask = possible & BitBoard::<W, H>::column_mask(col);
            if mask.is_not_zero() {
                let (child_key, child_index) = self.child_key_index(board, mask, half_turn + 1);
                *slot = (mask, child_key, child_index);
            }
        }
        let mut moves = MoveSorter::default();
        for col in Self::COLUMN_ORDER.into_iter().rev() {
            let (mask, child_key, child_index) = child_entries[col];
            if mask.is_not_zero() {
                moves.add(mask, Self::heuristic(board, mask), child_key, child_index);
            }
        }

        for entry in moves {
            let next = entry.mask;
            let next_key = entry.key;
            let next_index = entry.index;
            let mut new_board = *board;
            new_board.play_mask(next);
            let score = -self.negamax(&new_board, next_key, next_index, -beta, -alpha);

            if score >= beta {
                self.table.put_index(
                    key,
                    ply,
                    table_index,
                    (score + Self::MAX_SCORE - 2 * Self::MIN_SCORE + 2) as i8,
                );
                return score;
            }

            if score > alpha {
                alpha = score;
            }
        }

        self.table
            .put_index(key, ply, table_index, (alpha - Self::MIN_SCORE + 1) as i8);
        alpha
    }

    fn child_key_index(
        &self,
        board: &BitBoard<W, H>,
        mask: BitMask<W, H>,
        child_half_turn: i32,
    ) -> (BitMask<W, H>, usize) {
        let mut child = *board;
        child.play_mask(mask);
        let key = child.key();
        let index = if child_half_turn < Self::MAX_DEPTH - 2 {
            let child_ply = child_half_turn as usize;
            let index = self.table.index(key, child_ply);
            self.table.prefetch_index(child_ply, index);
            index
        } else {
            0
        };
        (key, index)
    }

    fn heuristic(position: &BitBoard<W, H>, mask: BitMask<W, H>) -> u32 {
        BitBoard::<W, H>::compute_winning_cells(position.curr() | mask, position.mask())
            .count_ones()
    }
}

impl<const W: usize, const H: usize> Default for Solver<W, H> {
    fn default() -> Self {
        Self {
            table: PlyTable::new(Self::TABLE_LOG_SIZE),
            book: None,
            searched: 0,
        }
    }
}

#[derive(Debug, Copy, Clone)]
struct MoveSorter<const W: usize, const H: usize>
where
    Board<W, H>: AsBitBoard,
{
    entries: [Entry<W, H>; W],
    len: usize,
}

impl<const W: usize, const H: usize> Default for MoveSorter<W, H>
where
    Board<W, H>: AsBitBoard,
{
    fn default() -> Self {
        Self {
            len: 0,
            entries: [Default::default(); W],
        }
    }
}

#[derive(Debug, Copy, Clone, Default)]
struct Entry<const W: usize, const H: usize>
where
    Board<W, H>: AsBitBoard,
{
    mask: BitMask<W, H>,
    key: BitMask<W, H>,
    index: usize,
    score: u32,
}

impl<const W: usize, const H: usize> MoveSorter<W, H>
where
    Board<W, H>: AsBitBoard,
{
    fn add(&mut self, mask: BitMask<W, H>, score: u32, key: BitMask<W, H>, index: usize) {
        let mut pos = self.len;
        while pos != 0 && self.entries[pos - 1].score > score {
            self.entries.swap(pos, pos - 1);
            pos -= 1;
        }
        self.entries[pos] = Entry {
            mask,
            key,
            index,
            score,
        };
        self.len += 1;
    }
}

impl<const W: usize, const H: usize> Iterator for MoveSorter<W, H>
where
    Board<W, H>: AsBitBoard,
{
    type Item = Entry<W, H>;

    fn next(&mut self) -> Option<Self::Item> {
        (self.len > 0).then(|| {
            self.len -= 1;
            self.entries[self.len]
        })
    }
}
