use std::fmt;

use num_traits::{PrimInt, Zero};

use super::{ply_table::PlyTable, OpeningBook};
use crate::board::{magic::*, BitBoard, Board};
use crate::{Error, Result};

/// Connect 4 solver for `W`x`H` boards using negamax, alpha-beta pruning, and
/// a transposition table.
pub struct Solver<const W: usize = 7, const H: usize = 6>
where
    Board<W, H>: BoardShape,
{
    table: PlyTable<W, H>,
    book: Option<OpeningBook<W, H>>,
    searched: u64,
}

impl<const W: usize, const H: usize> fmt::Debug for Solver<W, H>
where
    Board<W, H>: BoardShape,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Solver")
            .field("searched", &self.searched)
            .field("book_depth", &self.book.as_ref().map(|book| book.depth()))
            .field("table", &self.table)
            .finish()
    }
}

impl<const W: usize, const H: usize> Solver<W, H>
where
    Board<W, H>: BoardShape,
{
    // Log2 size of each ply partition; total capacity scales with board area.
    const PLY_TABLE_LOG_SIZE: usize = 14;

    const MAX_DEPTH: i32 = (W * H) as i32;
    pub(crate) const MIN_SCORE: i32 = -Self::MAX_DEPTH / 2 + 3;
    const MAX_SCORE: i32 = (Self::MAX_DEPTH + 1) / 2 - 3;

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
}

impl<const W: usize, const H: usize> Solver<W, H>
where
    Board<W, H>: BoardShape,
{
    /// Scores every playable column from the side-to-move's perspective.
    ///
    /// `None` marks a full column. Returns [`Error::PositionAlreadyWon`] if
    /// `board` already contains an alignment for either player.
    pub fn analyze(&mut self, board: &Board<W, H>) -> Result<[Option<i32>; W]> {
        self.analyze_inner(board.bitboard(), false)
    }

    /// Weak variant of [`Self::analyze`] that resolves outcome signs instead
    /// of exact distance-to-win scores.
    ///
    /// Returns [`Error::PositionAlreadyWon`] if `board` already contains an
    /// alignment for either player.
    pub fn analyze_weak(&mut self, board: &Board<W, H>) -> Result<[Option<i32>; W]> {
        self.analyze_inner(board.bitboard(), true)
    }

    fn analyze_inner(&mut self, board: &BitBoard<W, H>, weak: bool) -> Result<[Option<i32>; W]> {
        Self::check_position(board)?;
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

        Ok(evals)
    }

    /// Returns the exact score for `board` from the side-to-move's perspective.
    ///
    /// Positive scores are wins for the side to move, zero is a draw, and
    /// negative scores are losses. Larger magnitudes mean faster wins.
    ///
    /// Returns [`Error::PositionAlreadyWon`] if `board` already contains an
    /// alignment for either player.
    pub fn evaluate(&mut self, board: &Board<W, H>) -> Result<i32> {
        Self::check_position(board.bitboard())?;
        Ok(self.evaluate_position(board.bitboard()))
    }

    fn check_position(board: &BitBoard<W, H>) -> Result<()> {
        if board.has_any_alignment() {
            Err(Error::PositionAlreadyWon)
        } else {
            Ok(())
        }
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
    /// Returns [`Error::PositionAlreadyWon`] if `board` already contains an
    /// alignment for either player.
    pub fn evaluate_weak(&mut self, board: &Board<W, H>) -> Result<i32> {
        Self::check_position(board.bitboard())?;
        Ok(self.evaluate_weak_position(board.bitboard()))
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
            self.table.index(key)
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
            debug_assert_eq!(self.table.index(key), table_index);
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

        let node = Node {
            key,
            ply,
            table_index,
        };
        let move_count = possible.count_ones();
        if move_count == 1 {
            let (child_key, child_index) = self.child_key_index(board, possible, half_turn + 1);
            let child = Child {
                mask: possible,
                key: child_key,
                index: child_index,
            };
            return self.search_children(board, node, alpha, beta, std::iter::once(child));
        }

        if move_count == 2 {
            let rest = possible & (possible - BitMask::<W, H>::from(1));
            let low = possible ^ rest;
            let high = rest;
            let low_col = low.trailing_zeros() as usize / (H + 1);
            let high_col = high.trailing_zeros() as usize / (H + 1);
            let low_score = Self::heuristic(board, low);
            let high_score = Self::heuristic(board, high);
            let low_rank = MoveSorter::<W, H>::center_rank(low_col);
            let high_rank = MoveSorter::<W, H>::center_rank(high_col);
            let moves =
                if high_score > low_score || (high_score == low_score && high_rank < low_rank) {
                    [high, low]
                } else {
                    [low, high]
                };
            let children = moves.map(|mask| {
                let (child_key, child_index) = self.child_key_index(board, mask, half_turn + 1);
                Child {
                    mask,
                    key: child_key,
                    index: child_index,
                }
            });
            return self.search_children(board, node, alpha, beta, children);
        }

        let moves = self.build_moves(board, possible, half_turn);
        self.search_children(board, node, alpha, beta, moves)
    }

    #[inline(always)]
    fn search_children<I>(
        &mut self,
        board: &BitBoard<W, H>,
        node: Node<W, H>,
        mut alpha: i32,
        beta: i32,
        children: I,
    ) -> i32
    where
        I: IntoIterator<Item = Child<W, H>>,
    {
        for child in children {
            let mut new_board = *board;
            new_board.play_mask(child.mask);
            let score = -self.negamax(&new_board, child.key, child.index, -beta, -alpha);
            if score >= beta {
                self.table.put_index(
                    node.key,
                    node.ply,
                    node.table_index,
                    (score + Self::MAX_SCORE - 2 * Self::MIN_SCORE + 2) as i8,
                );
                return score;
            }
            if score > alpha {
                alpha = score;
            }
        }
        self.table.put_index(
            node.key,
            node.ply,
            node.table_index,
            (alpha - Self::MIN_SCORE + 1) as i8,
        );
        alpha
    }

    #[inline]
    fn build_moves(
        &self,
        board: &BitBoard<W, H>,
        possible: BitMask<W, H>,
        half_turn: i32,
    ) -> MoveSorter<W, H> {
        let mut moves = MoveSorter::default();
        let mut remaining = possible;
        let one = BitMask::<W, H>::from(1);
        while remaining.is_not_zero() {
            let rest = remaining & (remaining - one);
            let mask = remaining ^ rest;
            remaining = rest;
            let col = mask.trailing_zeros() as usize / (H + 1);
            let (child_key, child_index) = self.child_key_index(board, mask, half_turn + 1);
            moves.add(
                Child {
                    mask,
                    key: child_key,
                    index: child_index,
                },
                MoveSorter::<W, H>::center_rank(col),
                Self::heuristic(board, mask),
            );
        }
        moves
    }

    #[inline]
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
            let index = self.table.index(key);
            self.table.prefetch_index(child_ply, index);
            index
        } else {
            0
        };
        (key, index)
    }

    #[inline(always)]
    fn heuristic(position: &BitBoard<W, H>, mask: BitMask<W, H>) -> u32 {
        BitBoard::<W, H>::compute_winning_cells(position.curr() | mask, position.mask())
            .count_ones()
    }
}

impl<const W: usize, const H: usize> Default for Solver<W, H>
where
    Board<W, H>: BoardShape,
{
    fn default() -> Self {
        Self {
            table: PlyTable::new(Self::PLY_TABLE_LOG_SIZE),
            book: None,
            searched: 0,
        }
    }
}

#[derive(Debug, Copy, Clone)]
struct MoveSorter<const W: usize, const H: usize>
where
    Board<W, H>: BoardShape,
{
    entries: [Entry<W, H>; W],
    len: usize,
}

impl<const W: usize, const H: usize> Default for MoveSorter<W, H>
where
    Board<W, H>: BoardShape,
{
    fn default() -> Self {
        Self {
            len: 0,
            entries: [Entry::default(); W],
        }
    }
}

#[derive(Debug, Copy, Clone)]
struct Node<const W: usize, const H: usize>
where
    Board<W, H>: BoardShape,
{
    key: BitMask<W, H>,
    ply: usize,
    table_index: usize,
}

#[derive(Debug, Copy, Clone)]
struct Child<const W: usize, const H: usize>
where
    Board<W, H>: BoardShape,
{
    mask: BitMask<W, H>,
    key: BitMask<W, H>,
    index: usize,
}

impl<const W: usize, const H: usize> Default for Child<W, H>
where
    Board<W, H>: BoardShape,
{
    fn default() -> Self {
        Self {
            mask: BitMask::<W, H>::default(),
            key: BitMask::<W, H>::default(),
            index: 0,
        }
    }
}

#[derive(Debug, Copy, Clone)]
struct Entry<const W: usize, const H: usize>
where
    Board<W, H>: BoardShape,
{
    child: Child<W, H>,
    rank: u8,
    score: u32,
}

impl<const W: usize, const H: usize> Default for Entry<W, H>
where
    Board<W, H>: BoardShape,
{
    fn default() -> Self {
        Self {
            child: Child::default(),
            rank: 0,
            score: 0,
        }
    }
}

impl<const W: usize, const H: usize> MoveSorter<W, H>
where
    Board<W, H>: BoardShape,
{
    #[inline(always)]
    fn center_rank(col: usize) -> u8 {
        let center = W / 2;
        let dist = col.abs_diff(center);
        if dist == 0 {
            0
        } else if col < center {
            (2 * dist - 1) as u8
        } else {
            (2 * dist) as u8
        }
    }

    #[inline(always)]
    fn add(&mut self, child: Child<W, H>, rank: u8, score: u32) {
        let entry = Entry { child, rank, score };
        let mut pos = self.len;
        while pos != 0 && Self::is_better(&self.entries[pos - 1], &entry) {
            self.entries[pos] = self.entries[pos - 1];
            pos -= 1;
        }
        self.entries[pos] = entry;
        self.len += 1;
    }

    #[inline(always)]
    fn is_better(a: &Entry<W, H>, b: &Entry<W, H>) -> bool {
        a.score > b.score || (a.score == b.score && a.rank < b.rank)
    }
}

impl<const W: usize, const H: usize> Iterator for MoveSorter<W, H>
where
    Board<W, H>: BoardShape,
{
    type Item = Child<W, H>;

    #[inline(always)]
    fn next(&mut self) -> Option<Self::Item> {
        if self.len == 0 {
            None
        } else {
            self.len -= 1;
            Some(self.entries[self.len].child)
        }
    }
}
