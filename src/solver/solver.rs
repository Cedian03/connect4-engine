use std::fmt;
use std::mem::MaybeUninit;

use num_traits::{PrimInt, Zero};

use super::{
    ply_table::{PlyTable, TableIndex},
    OpeningBook,
};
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
            TableIndex::NONE
        };
        let opponent_win = board.opponent_winning_cells();
        while min < max {
            let mut med = min + (max - min) / 2;
            if med <= 0 && min / 2 < med {
                med = min / 2
            } else if med >= 0 && max / 2 > med {
                med = max / 2
            }

            let r = self.negamax(
                board,
                key,
                table_index,
                opponent_win,
                half_turn,
                med,
                med + 1,
            );

            if r <= med {
                max = r
            } else {
                min = r
            }
        }

        min
    }

    #[allow(clippy::too_many_arguments)]
    fn negamax(
        &mut self,
        board: &BitBoard<W, H>,
        key: BitMask<W, H>,
        table_index: TableIndex,
        opponent_win: BitMask<W, H>,
        half_turn: i32,
        mut alpha: i32,
        mut beta: i32,
    ) -> i32 {
        debug_assert!(alpha < beta);
        debug_assert!(!board.can_win_next());

        self.searched += 1;

        let ply = half_turn as usize;
        let has_table = half_turn < Self::MAX_DEPTH - 2;
        if has_table {
            debug_assert_eq!(self.table.index(key), table_index);
        }

        let possible = board.possible_non_losing_moves(opponent_win);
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
            let child_index = self.child_index(board, possible, half_turn + 1);
            let child_opponent_win = Self::winning_cells_after(board, possible) & !possible;
            let child = Child {
                mask: possible,
                opponent_win: child_opponent_win,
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
            let low_win = Self::winning_cells_after(board, low) & !low;
            let high_win = Self::winning_cells_after(board, high) & !high;
            let low_score = low_win.count_ones();
            let high_score = high_win.count_ones();
            let low_rank = MoveList::<W, H>::center_rank(low_col);
            let high_rank = MoveList::<W, H>::center_rank(high_col);
            let moves =
                if high_score > low_score || (high_score == low_score && high_rank < low_rank) {
                    [(high, high_win), (low, low_win)]
                } else {
                    [(low, low_win), (high, high_win)]
                };
            let children = moves.map(|(mask, opponent_win)| {
                let child_index = self.child_index(board, mask, half_turn + 1);
                Child {
                    mask,
                    opponent_win,
                    index: child_index,
                }
            });
            return self.search_children(board, node, alpha, beta, children);
        }

        let mut moves = MoveList::new();
        self.build_moves(board, possible, half_turn, &mut moves);
        self.search_children(board, node, alpha, beta, &mut moves)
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
            let key = new_board.key();
            let score = -self.negamax(
                &new_board,
                key,
                child.index,
                child.opponent_win,
                node.ply as i32 + 1,
                -beta,
                -alpha,
            );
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
        moves: &mut MoveList<W, H>,
    ) {
        #[cfg(target_arch = "x86_64")]
        if W == 7 && H == 6 && avx2_available_7x6() {
            self.build_moves_7x6(board, possible, half_turn, moves);
            return;
        }

        let mut remaining = possible;
        let one = BitMask::<W, H>::from(1);
        while remaining.is_not_zero() {
            let rest = remaining & (remaining - one);
            let mask = remaining ^ rest;
            remaining = rest;
            let col = mask.trailing_zeros() as usize / (H + 1);
            let child_index = self.child_index(board, mask, half_turn + 1);
            let opponent_win = Self::winning_cells_after(board, mask) & !mask;
            moves.add(
                Child {
                    mask,
                    opponent_win,
                    index: child_index,
                },
                MoveList::<W, H>::center_rank(col),
                opponent_win.count_ones(),
            );
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[inline]
    fn build_moves_7x6(
        &self,
        board: &BitBoard<W, H>,
        possible: BitMask<W, H>,
        half_turn: i32,
        list: &mut MoveList<W, H>,
    ) {
        let mut remaining = possible;
        let one = BitMask::<W, H>::from(1);
        let mut moves_u64 = [0u64; 8];
        let mut len = 0;
        while remaining.is_not_zero() {
            let rest = remaining & (remaining - one);
            let mask = remaining ^ rest;
            remaining = rest;
            list.children[len].write(Child {
                mask,
                opponent_win: BitMask::<W, H>::default(),
                index: self.child_index(board, mask, half_turn + 1),
            });
            moves_u64[len] = mask.as_u64();
            len += 1;
        }

        let mut out = [0u64; 8];
        #[cfg(target_feature = "avx2")]
        BitBoard::<W, H>::batch_winning_cells_7x6(
            board.curr().as_u64(),
            board.mask().as_u64(),
            &moves_u64,
            &mut out,
            len,
        );
        #[cfg(not(target_feature = "avx2"))]
        // SAFETY: `build_moves_7x6` is only called after `avx2_available_7x6`.
        unsafe {
            BitBoard::<W, H>::batch_winning_cells_7x6(
                board.curr().as_u64(),
                board.mask().as_u64(),
                &moves_u64,
                &mut out,
                len,
            );
        }

        for (i, &out_i) in out.iter().take(len).enumerate() {
            let opponent_win = BitMask::<W, H>::from_u64(out_i);
            // SAFETY: slot `i` was written in the collection loop above.
            let child = unsafe { list.children[i].assume_init_mut() };
            child.opponent_win = opponent_win;
            let rank = CENTER_RANK_7X6[(child.mask.trailing_zeros() as usize) & 63];
            let score = opponent_win.count_ones();
            list.keys[i] = MoveSortKey::new(score, rank, i);
        }
        list.len = len;
        list.cursor = W;
        list.sort_keys_7();
    }

    #[inline]
    fn child_index(
        &self,
        board: &BitBoard<W, H>,
        mask: BitMask<W, H>,
        child_half_turn: i32,
    ) -> TableIndex {
        if child_half_turn < Self::MAX_DEPTH - 2 {
            let key = (board.curr() ^ board.mask()) + (board.mask() | mask);
            let child_ply = child_half_turn as usize;
            let index = self.table.index(key);
            self.table.prefetch_index(child_ply, index);
            index
        } else {
            TableIndex::NONE
        }
    }

    #[inline(always)]
    fn winning_cells_after(position: &BitBoard<W, H>, mask: BitMask<W, H>) -> BitMask<W, H> {
        BitBoard::<W, H>::compute_winning_cells(position.curr() | mask, position.mask())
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

struct MoveList<const W: usize, const H: usize>
where
    Board<W, H>: BoardShape,
{
    children: [MaybeUninit<Child<W, H>>; W],
    keys: [MoveSortKey; W],
    cursor: usize,
    len: usize,
}

impl<const W: usize, const H: usize> MoveList<W, H>
where
    Board<W, H>: BoardShape,
{
    #[inline(always)]
    fn new() -> Self {
        Self {
            children: [MaybeUninit::uninit(); W],
            keys: [MoveSortKey::default(); W],
            cursor: 0,
            len: 0,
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
    table_index: TableIndex,
}

#[derive(Debug, Copy, Clone)]
struct Child<const W: usize, const H: usize>
where
    Board<W, H>: BoardShape,
{
    mask: BitMask<W, H>,
    opponent_win: BitMask<W, H>,
    index: TableIndex,
}

/// Packed move-ordering key: `score | (15 - rank) | slot`.
///
/// Larger keys sort better: higher score first, then lower center rank, then
/// later discovery slot to preserve the previous tie-breaking order.
#[repr(transparent)]
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
struct MoveSortKey(u32);

impl MoveSortKey {
    const SLOT_BITS: u32 = 4;
    const SLOT_MASK: u32 = (1 << Self::SLOT_BITS) - 1;
    const MAX_RANK: u8 = Self::SLOT_MASK as u8;

    #[inline(always)]
    fn new(score: u32, rank: u8, slot: usize) -> Self {
        debug_assert!(rank <= Self::MAX_RANK);
        debug_assert!(slot <= Self::SLOT_MASK as usize);
        Self((score << 8) | (u32::from(Self::MAX_RANK - rank) << Self::SLOT_BITS) | slot as u32)
    }

    #[inline(always)]
    fn slot(self) -> usize {
        (self.0 & Self::SLOT_MASK) as usize
    }
}

#[cfg(target_arch = "x86_64")]
const fn center_rank_7x6_table() -> [u8; 64] {
    let column_ranks = [5u8, 3, 1, 0, 2, 4, 6];
    let mut table = [0u8; 64];
    let mut col = 0;
    while col < 7 {
        let mut row = 0;
        while row < 7 {
            table[col * 7 + row] = column_ranks[col];
            row += 1;
        }
        col += 1;
    }
    table
}

#[cfg(target_arch = "x86_64")]
const CENTER_RANK_7X6: [u8; 64] = center_rank_7x6_table();

#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
#[inline(always)]
fn avx2_available_7x6() -> bool {
    true
}

#[cfg(all(target_arch = "x86_64", not(target_feature = "avx2")))]
#[inline(always)]
fn avx2_available_7x6() -> bool {
    std::arch::is_x86_feature_detected!("avx2")
}

impl<const W: usize, const H: usize> MoveList<W, H>
where
    Board<W, H>: BoardShape,
{
    #[inline(always)]
    fn center_rank(col: usize) -> u8 {
        let center = W / 2;
        let dist = col.abs_diff(center);
        (2 * dist - usize::from(col < center)) as u8
    }

    #[inline(always)]
    fn add(&mut self, child: Child<W, H>, rank: u8, score: u32) {
        let slot = self.len;
        self.children[slot].write(child);
        let key = MoveSortKey::new(score, rank, slot);
        let mut pos = slot;
        while pos != 0 && self.keys[pos - 1] > key {
            self.keys[pos] = self.keys[pos - 1];
            pos -= 1;
        }
        self.keys[pos] = key;
        self.len += 1;
        self.cursor = self.len;
    }

    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    fn sort_keys_7(&mut self) {
        macro_rules! compare_exchange {
            ($a:expr, $b:expr) => {{
                let a = self.keys[$a];
                let b = self.keys[$b];
                self.keys[$a] = a.min(b);
                self.keys[$b] = a.max(b);
            }};
        }

        compare_exchange!(0, 6);
        compare_exchange!(2, 3);
        compare_exchange!(4, 5);
        compare_exchange!(0, 2);
        compare_exchange!(1, 4);
        compare_exchange!(3, 6);
        compare_exchange!(0, 1);
        compare_exchange!(2, 5);
        compare_exchange!(3, 4);
        compare_exchange!(1, 2);
        compare_exchange!(4, 6);
        compare_exchange!(2, 3);
        compare_exchange!(4, 5);
        compare_exchange!(1, 2);
        compare_exchange!(3, 4);
        compare_exchange!(5, 6);
    }
}

impl<const W: usize, const H: usize> Iterator for MoveList<W, H>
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
            self.cursor -= 1;
            let slot = self.keys[self.cursor].slot();
            debug_assert!(slot < W);
            // SAFETY: sort keys only contain slots written by `add` or the SIMD builder.
            Some(unsafe { self.children.get_unchecked(slot).assume_init() })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::MoveSortKey;

    #[test]
    fn move_sort_key_orders_by_score_rank_and_slot() {
        let center = MoveSortKey::new(2, 0, 0);
        let edge = MoveSortKey::new(2, 1, 2);
        let later_tie = MoveSortKey::new(2, 0, 3);
        let better_score = MoveSortKey::new(3, 6, 0);

        assert!(center > edge);
        assert!(later_tie > center);
        assert!(better_score > center);
        assert_eq!(later_tie.slot(), 3);
        assert_eq!(edge.slot(), 2);
    }
}
