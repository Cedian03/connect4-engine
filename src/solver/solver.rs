use std::fmt;
use std::mem::MaybeUninit;

use num_traits::{PrimInt, Zero};

use super::{
    ply_table::{PlyTable, TableIndex},
    OpeningBook,
};
use crate::board::{shapes::*, BitBoard, Board};
use crate::{Error, Result};

/// Connect 4 solver for `W`x`H` boards using negamax, alpha-beta pruning, and
/// a transposition table.
///
/// Supported boards satisfy `W >= 4`, `H >= 4`, and `W * (H + 1) <= 128`.
/// See [`BoardShape`] for details.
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

    const SCORE_RANGE: i32 = Self::MAX_SCORE - Self::MIN_SCORE + 1;
    // Table codes use 1..=2 * SCORE_RANGE and 0 marks an empty entry.
    const _SCORE_CODE_FITS_U8: () = assert!(2 * Self::SCORE_RANGE <= u8::MAX as i32);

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
    /// Playable columns score `Some(1)` for a win, `Some(0)` for a draw, and
    /// `Some(-1)` for a loss. Returns [`Error::PositionAlreadyWon`] if `board`
    /// already contains an alignment for either player.
    pub fn analyze_weak(&mut self, board: &Board<W, H>) -> Result<[Option<i32>; W]> {
        self.analyze_inner(board.bitboard(), true)
    }

    fn analyze_inner(&mut self, board: &BitBoard<W, H>, weak: bool) -> Result<[Option<i32>; W]> {
        Self::check_position(board)?;
        let mut evals = [None; W];
        for (col, slot) in evals.iter_mut().enumerate() {
            if board.can_play_column(col) {
                if board.is_winning_column(col) {
                    *slot = Some(if weak {
                        1
                    } else {
                        (Self::MAX_DEPTH + 1 - board.half_turn()) / 2
                    });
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
            Some(self.table.index(key))
        } else {
            None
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
        table_index: Option<TableIndex>,
        opponent_win: BitMask<W, H>,
        half_turn: i32,
        mut alpha: i32,
        mut beta: i32,
    ) -> i32 {
        debug_assert!(alpha < beta);
        debug_assert!(!board.can_win_next());

        self.searched += 1;

        let ply = half_turn as usize;
        let possible = board.possible_non_losing_moves(opponent_win);
        if possible.is_zero() {
            return -(Self::MAX_DEPTH - half_turn) / 2;
        }

        if half_turn >= Self::MAX_DEPTH - 2 {
            return 0;
        }

        let table_index = table_index.expect("in-table node must have a table index");
        debug_assert_eq!(self.table.index(key), table_index);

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
            if val > Self::SCORE_RANGE {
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
                    (score + Self::MAX_SCORE - 2 * Self::MIN_SCORE + 2) as u8,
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
            (alpha - Self::MIN_SCORE + 1) as u8,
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
            list.write_7x6_candidate(
                len,
                Child {
                    mask,
                    opponent_win: BitMask::<W, H>::default(),
                    index: self.child_index(board, mask, half_turn + 1),
                },
            );
            moves_u64[len] = mask.as_u64();
            len += 1;
        }

        let mut out = [0u64; 8];
        #[cfg(target_feature = "avx2")]
        BitBoard::<7, 6>::batch_winning_cells_7x6(
            board.curr().as_u64(),
            board.mask().as_u64(),
            &moves_u64,
            &mut out,
            len,
        );
        #[cfg(not(target_feature = "avx2"))]
        // SAFETY: `build_moves_7x6` is only called after `avx2_available_7x6`.
        unsafe {
            BitBoard::<7, 6>::batch_winning_cells_7x6(
                board.curr().as_u64(),
                board.mask().as_u64(),
                &moves_u64,
                &mut out,
                len,
            );
        }

        for (i, &out_i) in out.iter().take(len).enumerate() {
            list.set_7x6_opponent_win(i, BitMask::<W, H>::from_u64(out_i));
        }
        list.finish_7x6_sorted(len);
    }

    #[inline]
    fn child_index(
        &self,
        board: &BitBoard<W, H>,
        mask: BitMask<W, H>,
        child_half_turn: i32,
    ) -> Option<TableIndex> {
        if child_half_turn < Self::MAX_DEPTH - 2 {
            let key = (board.curr() ^ board.mask()) + (board.mask() | mask);
            let child_ply = child_half_turn as usize;
            let index = self.table.index(key);
            self.table.prefetch_index(child_ply, index);
            Some(index)
        } else {
            None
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
    index: Option<TableIndex>,
}

/// Packed move-ordering key.
///
/// Layout: `score << 16 | (255 - rank) << 8 | slot`.
/// Larger keys sort better: higher score first, then lower center rank, then
/// later discovery slot to preserve the previous tie-breaking order.
#[repr(transparent)]
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
struct MoveSortKey(u32);

impl MoveSortKey {
    const SLOT_BITS: u32 = 8;
    const RANK_BITS: u32 = 8;
    const SLOT_MASK: u32 = (1 << Self::SLOT_BITS) - 1;
    const RANK_SHIFT: u32 = Self::SLOT_BITS;
    const SCORE_SHIFT: u32 = Self::SLOT_BITS + Self::RANK_BITS;
    const MAX_RANK: u8 = u8::MAX;
    const MAX_SCORE: u32 = u32::MAX >> Self::SCORE_SHIFT;

    #[inline(always)]
    fn new(score: u32, rank: u8, slot: usize) -> Self {
        debug_assert!(slot <= Self::SLOT_MASK as usize);
        debug_assert!(score <= Self::MAX_SCORE);
        Self(
            (score << Self::SCORE_SHIFT)
                | (u32::from(Self::MAX_RANK - rank) << Self::RANK_SHIFT)
                | slot as u32,
        )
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
    fn write_7x6_candidate(&mut self, slot: usize, child: Child<W, H>) {
        debug_assert!(slot < W);
        self.children[slot].write(child);
    }

    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    fn set_7x6_opponent_win(&mut self, slot: usize, opponent_win: BitMask<W, H>) {
        // SAFETY: the caller initialized `slot` before calling this method.
        let child = unsafe { self.children[slot].assume_init_mut() };
        child.opponent_win = opponent_win;
        let rank = CENTER_RANK_7X6[(child.mask.trailing_zeros() as usize) & 63];
        self.keys[slot] = MoveSortKey::new(opponent_win.count_ones(), rank, slot);
    }

    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    fn finish_7x6_sorted(&mut self, len: usize) {
        debug_assert_eq!((W, H), (7, 6));
        debug_assert!(len <= W);
        // Unused keys stay `MoveSortKey::default() == 0`. Real keys always
        // have a non-zero rank field, so ascending sort moves padding to the
        // front and leaves the valid keys at the end. The iterator then walks
        // backwards from `W` for `len` steps.
        self.len = len;
        self.cursor = W;
        self.sort_keys_7();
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
    use super::*;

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

    #[test]
    fn move_sort_key_supports_widest_board() {
        let key = MoveSortKey::new(10, 24, 24);
        assert_eq!(key.slot(), 24);
        assert!(key < MoveSortKey::new(10, 23, 24));
        assert!(key > MoveSortKey::new(10, 24, 23));
        assert!(MoveSortKey::new(127, 0, 0) > MoveSortKey::new(126, 24, 24));
        assert_eq!(MoveSortKey::new(MoveSortKey::MAX_SCORE, 24, 24).slot(), 24);
    }

    #[test]
    fn move_list_supports_widest_board_slots_and_ranks() {
        let mut list = MoveList::<25, 4>::new();
        for i in 0..25 {
            list.add(
                Child {
                    mask: BitMask::<25, 4>::from(1u8) << i,
                    opponent_win: BitMask::<25, 4>::from(0u8),
                    index: None,
                },
                i as u8,
                (25 - i) as u32,
            );
        }
        let mut masks: Vec<_> = (&mut list).map(|child| child.mask).collect();
        assert_eq!(masks.len(), 25);
        masks.sort_unstable();
        let expected: Vec<_> = (0..25).map(|i| BitMask::<25, 4>::from(1u8) << i).collect();
        assert_eq!(masks, expected);
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn partial_7x6_move_list_sorts_valid_keys_to_end() {
        for len in 3..=7usize {
            let mut list = MoveList::<7, 6>::new();
            for i in 0..len {
                list.write_7x6_candidate(
                    i,
                    Child {
                        mask: BitMask::<7, 6>::from(1u8 << i),
                        opponent_win: BitMask::<7, 6>::from(0u8),
                        index: None,
                    },
                );
                list.set_7x6_opponent_win(i, BitMask::<7, 6>::from(0u8));
            }
            list.finish_7x6_sorted(len);
            assert!(list.keys[..7 - len]
                .iter()
                .all(|key| *key == MoveSortKey::default()));
            let mut slots: Vec<usize> = list.keys[7 - len..].iter().map(|key| key.slot()).collect();
            assert!(list.keys[7 - len..]
                .windows(2)
                .all(|pair| pair[0] <= pair[1]));
            slots.sort_unstable();
            assert_eq!(slots, (0..len).collect::<Vec<_>>());
            assert_eq!((&mut list).count(), len);
        }
    }
}
