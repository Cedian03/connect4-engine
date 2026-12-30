use num_traits::{ConstZero, PrimInt, Zero};

use super::{shapes::*, Board};

#[cfg(target_arch = "x86_64")]
macro_rules! batch_winning_cells_7x6_avx2_body {
    ($cur:expr, $occupied:expr, $moves:expr, $out:expr, $len:expr) => {{
        use std::arch::x86_64::*;

        // SAFETY: callers only invoke this when AVX2 is available at compile
        // time or after a runtime feature check. `$moves` and `$out` are
        // 8-element arrays.
        unsafe {
            let cur = _mm256_set1_epi64x($cur as i64);
            let occupied = _mm256_set1_epi64x($occupied as i64);
            let board_mask =
                _mm256_set1_epi64x(0b0111111_0111111_0111111_0111111_0111111_0111111_0111111);

            for chunk in [0, 4] {
                if chunk >= $len {
                    break;
                }
                let values = _mm256_loadu_si256($moves.as_ptr().add(chunk).cast());
                let x = _mm256_or_si256(cur, values);

                let mut r = _mm256_and_si256(
                    _mm256_and_si256(_mm256_slli_epi64::<1>(x), _mm256_slli_epi64::<2>(x)),
                    _mm256_slli_epi64::<3>(x),
                );

                macro_rules! direction {
                    ($shift:literal) => {{
                        let a = _mm256_slli_epi64::<$shift>(x);
                        let b = _mm256_slli_epi64::<{ 2 * $shift }>(x);
                        let c = _mm256_slli_epi64::<{ 3 * $shift }>(x);
                        let d = _mm256_srli_epi64::<$shift>(x);
                        let e = _mm256_srli_epi64::<{ 2 * $shift }>(x);
                        let f = _mm256_srli_epi64::<{ 3 * $shift }>(x);

                        let p = _mm256_and_si256(a, b);
                        let q = _mm256_and_si256(d, e);
                        let t1 = _mm256_and_si256(p, c);
                        let t2 = _mm256_and_si256(p, d);
                        let t3 = _mm256_and_si256(q, a);
                        let t4 = _mm256_and_si256(q, f);
                        r = _mm256_or_si256(
                            r,
                            _mm256_or_si256(_mm256_or_si256(t1, t2), _mm256_or_si256(t3, t4)),
                        );
                    }};
                }

                direction!(7);
                direction!(8);
                direction!(6);

                let excluded = _mm256_or_si256(occupied, values);
                let cells = _mm256_and_si256(_mm256_andnot_si256(excluded, r), board_mask);
                _mm256_storeu_si256($out.as_mut_ptr().add(chunk).cast(), cells);
            }
        }
    }};
}

#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct BitBoard<const W: usize = 7, const H: usize = 6>
where
    Board<W, H>: BoardShape,
{
    curr: BitMask<W, H>,
    mask: BitMask<W, H>,
}

impl<const W: usize, const H: usize> BitBoard<W, H>
where
    Board<W, H>: BoardShape,
{
    pub(crate) const fn new() -> Self {
        Self {
            curr: <BitMask<W, H>>::ZERO,
            mask: <BitMask<W, H>>::ZERO,
        }
    }

    #[inline(always)]
    pub(crate) fn curr(&self) -> BitMask<W, H> {
        self.curr
    }

    #[inline(always)]
    pub(crate) fn mask(&self) -> BitMask<W, H> {
        self.mask
    }

    #[inline(always)]
    pub(crate) fn half_turn(&self) -> i32 {
        self.mask.count_ones() as i32
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.mask.is_zero()
    }

    pub(crate) fn is_full(&self) -> bool {
        self.mask == Self::board_mask()
    }

    pub(crate) fn play_column(&mut self, col: usize) {
        Self::debug_assert_column_bound(col);
        self.play_mask(self.possible_mask_column(col))
    }

    #[inline(always)]
    pub(crate) fn play_mask(&mut self, mask: BitMask<W, H>) {
        self.curr ^= self.mask;
        self.mask |= mask;
    }

    #[inline(always)]
    pub(crate) fn possible_non_losing_moves(&self, opponent_win: BitMask<W, H>) -> BitMask<W, H> {
        let mut possible_mask = self.possible_mask();
        let forced_moves = possible_mask & opponent_win;

        if forced_moves.is_not_zero() {
            if forced_moves.count_ones() > 1 {
                return <BitMask<W, H>>::from(0);
            } else {
                possible_mask = forced_moves;
            }
        }

        possible_mask & !(opponent_win >> 1)
    }

    #[inline(always)]
    pub(crate) fn can_play_column(&self, col: usize) -> bool {
        col < W && self.possible_mask_column(col).is_not_zero()
    }

    pub(crate) fn possible_row_in_column(&self, col: usize) -> usize {
        Self::debug_assert_column_bound(col);
        (self.possible_mask_column(col).trailing_zeros() % (H as u32 + 1)) as usize
    }

    #[inline(always)]
    fn possible_mask_column(&self, col: usize) -> BitMask<W, H> {
        Self::debug_assert_column_bound(col);
        self.possible_mask() & Self::column_mask(col)
    }

    #[inline(always)]
    fn possible_mask(&self) -> BitMask<W, H> {
        (self.mask + Self::bottom_mask()) & Self::board_mask()
    }

    #[inline(always)]
    pub(crate) fn can_win_next(&self) -> bool {
        (self.winning_cells() & self.possible_mask()).is_not_zero()
    }

    #[inline(always)]
    pub(crate) fn is_winning_column(&self, col: usize) -> bool {
        Self::debug_assert_column_bound(col);
        (self.winning_cells() & self.possible_mask() & Self::column_mask(col)).is_not_zero()
    }

    #[inline(always)]
    fn winning_cells(&self) -> BitMask<W, H> {
        Self::compute_winning_cells(self.curr, self.mask)
    }

    #[inline(always)]
    pub(crate) fn opponent_winning_cells(&self) -> BitMask<W, H> {
        Self::compute_winning_cells(self.curr ^ self.mask, self.mask)
    }

    #[inline(always)]
    fn shl(mask: BitMask<W, H>, shift: usize) -> BitMask<W, H> {
        if shift >= size_of::<BitMask<W, H>>() * 8 {
            <BitMask<W, H>>::from(0)
        } else {
            mask << shift
        }
    }

    #[inline(always)]
    fn shr(mask: BitMask<W, H>, shift: usize) -> BitMask<W, H> {
        if shift >= size_of::<BitMask<W, H>>() * 8 {
            <BitMask<W, H>>::from(0)
        } else {
            mask >> shift
        }
    }

    fn has_stones_alignment(stones: BitMask<W, H>) -> bool {
        let mut aligned =
            stones & Self::shr(stones, 1) & Self::shr(stones, 2) & Self::shr(stones, 3);
        for shift in [H, H + 1, H + 2] {
            aligned |= stones
                & Self::shr(stones, shift)
                & Self::shr(stones, 2 * shift)
                & Self::shr(stones, 3 * shift);
        }
        aligned.is_not_zero()
    }

    pub(crate) fn opponent_aligned(&self) -> bool {
        Self::has_stones_alignment(self.curr ^ self.mask)
    }

    #[inline(always)]
    pub(crate) fn current_aligned(&self) -> bool {
        Self::has_stones_alignment(self.curr)
    }

    pub(crate) fn has_any_alignment(&self) -> bool {
        self.opponent_aligned() || self.current_aligned()
    }

    #[inline(always)]
    pub(crate) fn compute_winning_cells(
        board: BitMask<W, H>,
        mask: BitMask<W, H>,
    ) -> BitMask<W, H> {
        let mut r = Self::shl(board, 1) & Self::shl(board, 2) & Self::shl(board, 3);

        let mut b = Self::shl(board, H + 1) & Self::shl(board, 2 * (H + 1));
        r |= b & Self::shl(board, 3 * (H + 1));
        r |= b & Self::shr(board, H + 1);
        b = Self::shr(board, H + 1) & Self::shr(board, 2 * (H + 1));
        r |= b & Self::shl(board, H + 1);
        r |= b & Self::shr(board, 3 * (H + 1));

        b = Self::shl(board, H) & Self::shl(board, 2 * H);
        r |= b & Self::shl(board, 3 * H);
        r |= b & Self::shr(board, H);
        b = Self::shr(board, H) & Self::shr(board, 2 * H);
        r |= b & Self::shl(board, H);
        r |= b & Self::shr(board, 3 * H);

        b = Self::shl(board, H + 2) & Self::shl(board, 2 * (H + 2));
        r |= b & Self::shl(board, 3 * (H + 2));
        r |= b & Self::shr(board, H + 2);
        b = Self::shr(board, H + 2) & Self::shr(board, 2 * (H + 2));
        r |= b & Self::shl(board, H + 2);
        r |= b & Self::shr(board, 3 * (H + 2));

        r & (Self::board_mask() ^ mask)
    }

    /// Full position key for the transposition table.
    ///
    /// `curr + mask` encodes both players' stones and uses the board's full
    /// bitmask width, so wide boards are not truncated.
    #[inline(always)]
    pub(crate) fn key(&self) -> BitMask<W, H> {
        self.curr + self.mask
    }

    /// Symmetric base-3 key, or `None` if it does not fit in `T`.
    ///
    /// Both column orders are tried and the smaller key is kept, so mirrored
    /// positions share a key. Overflow returns `None` instead of wrapping.
    #[inline(always)]
    pub(crate) fn key_3<T>(&self) -> Option<T>
    where
        T: PrimInt + From<u8>,
    {
        let three = <T as From<u8>>::from(3u8);
        let mut key_forward = T::zero();
        for col in 0..W {
            self.append_column_key_3(&mut key_forward, col, three)?;
        }

        let mut key_reverse = T::zero();
        for col in (0..W).rev() {
            self.append_column_key_3(&mut key_reverse, col, three)?;
        }

        Some(key_forward.min(key_reverse) / three)
    }

    // Append one column as base-3 digits plus a separator digit.
    #[inline(always)]
    fn append_column_key_3<T>(&self, key: &mut T, col: usize, three: T) -> Option<()>
    where
        T: PrimInt + From<u8>,
    {
        let mut board = Self::column_mask(col) & Self::bottom_mask();

        while (board & self.mask).is_not_zero() {
            *key = key.checked_mul(&three)?;

            let digit = if (board & self.curr).is_not_zero() {
                1u8
            } else {
                2u8
            };
            *key = key.checked_add(&<T as From<u8>>::from(digit))?;

            board <<= 1;
        }

        *key = key.checked_mul(&three)?;
        Some(())
    }

    pub(crate) fn cell_mask(col: usize, row: usize) -> BitMask<W, H> {
        Self::debug_assert_column_bound(col);
        Self::debug_assert_row_bound(row);
        <BitMask<W, H>>::from(1) << (col * (H + 1) + row)
    }

    #[inline(always)]
    pub(crate) fn column_mask(col: usize) -> BitMask<W, H> {
        Self::debug_assert_column_bound(col);
        ((<BitMask<W, H>>::from(1) << H) - <BitMask<W, H>>::from(1)) << (col * (H + 1))
    }

    pub(crate) fn bottom_mask() -> BitMask<W, H> {
        let mut mask = <BitMask<W, H>>::from(0);

        for _ in 0..W {
            mask <<= H + 1;
            mask |= <BitMask<W, H>>::from(1);
        }

        mask
    }

    pub(crate) fn board_mask() -> BitMask<W, H> {
        Self::bottom_mask() * ((<BitMask<W, H>>::from(1) << H) - <BitMask<W, H>>::from(1))
    }

    #[track_caller]
    fn debug_assert_column_bound(col: usize) {
        debug_assert!(
            col < W,
            "column out of bounds: column is {} but width is {}",
            col,
            W
        );
    }

    #[track_caller]
    fn debug_assert_row_bound(row: usize) {
        debug_assert!(
            row < H,
            "row out of bounds: row is {} but height is {}",
            row,
            H
        );
    }
}

impl BitBoard<7, 6> {
    /// Computes the child opponent-winning masks for up to 8 legal moves on a
    /// 7x6 board, four moves at a time.
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    #[inline(always)]
    pub(crate) fn batch_winning_cells_7x6(
        cur: u64,
        occupied: u64,
        moves: &[u64; 8],
        out: &mut [u64; 8],
        len: usize,
    ) {
        batch_winning_cells_7x6_avx2_body!(cur, occupied, moves, out, len);
    }

    /// Runtime-dispatched AVX2 variant for builds without compile-time AVX2.
    ///
    /// # Safety
    ///
    /// Caller must ensure AVX2 is supported by the CPU.
    #[cfg(all(target_arch = "x86_64", not(target_feature = "avx2")))]
    #[target_feature(enable = "avx2")]
    pub(crate) unsafe fn batch_winning_cells_7x6(
        cur: u64,
        occupied: u64,
        moves: &[u64; 8],
        out: &mut [u64; 8],
        len: usize,
    ) {
        batch_winning_cells_7x6_avx2_body!(cur, occupied, moves, out, len);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_standard_board_key_uses_native_width() {
        let key: u64 = BitBoard::<7, 6>::default().key();
        assert_eq!(key, 0);
    }

    #[test]
    fn test_key_fits_at_bitmask_boundary() {
        let mask = BitBoard::<8, 7>::board_mask();
        let board = BitBoard::<8, 7> { curr: mask, mask };
        assert_eq!(board.key(), mask + mask);
    }

    #[test]
    fn test_key_3_does_not_overflow_small_bitmask() {
        let mut board = BitBoard::<4, 5>::default();
        for col in [0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3] {
            board.play_column(col);
        }

        let key = board.key_3::<u128>().unwrap();
        assert!(key > u32::MAX as u128);
    }

    #[test]
    fn test_key_3_returns_none_when_too_large() {
        let mask = BitBoard::<25, 4>::board_mask();
        let board = BitBoard::<25, 4> {
            curr: 0u8.into(),
            mask,
        };

        assert_eq!(board.key_3::<u128>(), None);
    }

    #[test]
    fn test_key_3_narrow_matches_wide_within_book_depth() {
        let mut board = BitBoard::<7, 6>::default();
        for col in [3, 3, 3, 3, 3, 3, 2, 2, 2, 2, 2, 2, 4, 4] {
            board.play_column(col);
        }

        let wide = board.key_3::<u128>().unwrap();
        assert_eq!(board.key_3::<u64>(), Some(wide as u64));
    }

    #[test]
    fn test_full_standard_board_key_3_exceeds_u64() {
        let board = BitBoard::<7, 6> {
            curr: 0u64,
            mask: BitBoard::<7, 6>::board_mask(),
        };

        let key = board.key_3::<u128>().unwrap();
        assert!(key > u64::MAX as u128);
        assert_eq!(board.key_3::<u64>(), None);
    }
    #[cfg(target_arch = "x86_64")]
    #[test]
    fn test_batch_winning_cells_7x6_matches_scalar() {
        if !std::arch::is_x86_feature_detected!("avx2") {
            return;
        }
        let sequences = ["", "a", "abcd", "dgdgdg", "aaabbbcccddd", "cbafdfbe"];
        for sequence in sequences {
            let mut board = Board::<7, 6>::new();
            if !sequence.is_empty() {
                board.try_play_string(sequence).unwrap();
            }
            let position = board.bitboard();
            let mut remaining = position.possible_mask();
            let mut moves = [0u64; 8];
            let mut len = 0;
            while remaining != 0 && len < 8 {
                let rest = remaining & (remaining - 1);
                let mask = remaining ^ rest;
                remaining = rest;
                moves[len] = mask;
                len += 1;
            }
            if len == 0 {
                continue;
            }
            let mut out = [0u64; 8];
            #[cfg(target_feature = "avx2")]
            BitBoard::<7, 6>::batch_winning_cells_7x6(
                position.curr(),
                position.mask(),
                &moves,
                &mut out,
                len,
            );
            #[cfg(not(target_feature = "avx2"))]
            // SAFETY: guarded by the runtime AVX2 check above.
            unsafe {
                BitBoard::<7, 6>::batch_winning_cells_7x6(
                    position.curr(),
                    position.mask(),
                    &moves,
                    &mut out,
                    len,
                );
            }
            for i in 0..len {
                let expected = BitBoard::<7, 6>::compute_winning_cells(
                    position.curr() | moves[i],
                    position.mask(),
                ) & !moves[i];
                assert_eq!(out[i], expected, "sequence {sequence:?}, move index {i}");
            }
        }
    }
}
