use std::fmt;

use num_traits::Zero;

use crate::{char_to_col, Error, Result};

use super::{shapes::*, BitBoard, Disk};

/// A Connect 4 board with `W` columns and `H` rows.
///
/// Supported boards satisfy `W >= 4`, `H >= 4`, and `W * (H + 1) <= 128`.
/// See [`BoardShape`] for details.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct Board<const W: usize = 7, const H: usize = 6>
where
    Board<W, H>: BoardShape,
{
    position: BitBoard<W, H>,
}

impl<const W: usize, const H: usize> Board<W, H>
where
    Board<W, H>: BoardShape,
{
    /// Creates an empty board.
    pub const fn new() -> Self {
        Self {
            position: BitBoard::new(),
        }
    }

    pub(crate) fn bitboard(&self) -> &BitBoard<W, H> {
        &self.position
    }

    /// Plays a disk in `col` and returns `(row, did_win)`.
    ///
    /// Returns an error for an out-of-bounds column, a game that is already
    /// won or full, or a full column.
    pub fn play(&mut self, col: usize) -> Result<(usize, bool)> {
        if col >= W {
            return Err(Error::ColumnOutOfBounds(col));
        }

        if self.game_over() {
            return Err(Error::GameOver);
        }

        if !self.can_play_column(col) {
            return Err(Error::ColumnIsFull(col));
        }

        let row = self.position.possible_row_in_column(col);
        let did_win = self.position.is_winning_column(col);

        self.position.play_column(col);

        Ok((row, did_win))
    }

    /// Plays a sequence of columns atomically; on error the board is unchanged.
    pub fn try_play_sequence<I: IntoIterator<Item = usize>>(&mut self, sequence: I) -> Result<()> {
        let mut board = *self;
        for col in sequence {
            board.play(col)?;
        }
        *self = board;
        Ok(())
    }

    /// Plays a sequence of column letters atomically; on error the board is unchanged.
    pub fn try_play_string(&mut self, string: &str) -> Result<()> {
        let sequence = string
            .chars()
            .map(|ch| {
                char_to_col(ch)
                    .filter(|&col| col < W)
                    .ok_or(Error::InvalidColumn(ch))
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;

        self.try_play_sequence(sequence)
    }

    /// Returns the disk of the player whose turn it is.
    pub fn disk_to_play(&self) -> Disk {
        match self.half_turn() % 2 {
            0 => Disk::X,
            1 => Disk::O,
            _ => unreachable!(),
        }
    }

    /// Returns the disk at `(col, row)` or `None` if the cell is empty.
    ///
    /// Panics if `col >= W` or `row >= H`.
    pub fn get_cell(&self, col: usize, row: usize) -> Option<Disk> {
        assert!(
            col < W,
            "column out of bounds: column is {} but width is {}",
            col,
            W
        );

        assert!(
            row < H,
            "row out of bounds: row is {} but height is {}",
            row,
            H
        );

        let cell_mask = BitBoard::<W, H>::cell_mask(col, row);

        if (cell_mask & self.position.mask()).is_zero() {
            return None;
        }

        let disk_to_play = self.disk_to_play();
        if (cell_mask & self.position.curr()).is_zero() {
            Some(!disk_to_play)
        } else {
            Some(disk_to_play)
        }
    }

    /// Returns the number of moves played (plies).
    pub fn half_turn(&self) -> i32 {
        self.position.half_turn()
    }

    /// Returns the number of complete turns played.
    pub fn turn(&self) -> i32 {
        self.half_turn() / 2
    }

    /// Returns `true` if no moves have been played.
    pub fn is_empty(&self) -> bool {
        self.position.is_empty()
    }

    /// Returns the winner if either player currently has an alignment.
    pub fn winner(&self) -> Option<Disk> {
        if self.position.opponent_aligned() {
            Some(!self.disk_to_play())
        } else if self.position.current_aligned() {
            Some(self.disk_to_play())
        } else {
            None
        }
    }

    /// Returns `true` if every cell is occupied.
    pub fn is_full(&self) -> bool {
        self.position.is_full()
    }

    /// Returns `true` if the game has a winner or the board is full.
    pub fn game_over(&self) -> bool {
        self.winner().is_some() || self.is_full()
    }

    /// Returns true if the current player can win immediately by playing `col`.
    pub fn is_winning_move(&self, col: usize) -> bool {
        self.winner().is_none()
            && self.position.can_play_column(col)
            && self.position.is_winning_column(col)
    }

    /// Returns `true` if `col` is in bounds and not full.
    pub fn can_play_column(&self, col: usize) -> bool {
        self.position.can_play_column(col)
    }

    /// Returns `true` if the player to move can win on the next move.
    pub fn can_win_next(&self) -> bool {
        self.position.can_win_next()
    }

    /// Returns the board width.
    pub const fn width(&self) -> usize {
        W
    }

    /// Returns the board height.
    pub const fn height(&self) -> usize {
        H
    }
}

impl<const W: usize, const H: usize> fmt::Display for Board<W, H>
where
    Board<W, H>: BoardShape,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for row in (0..self.height()).rev() {
            if row != self.height() - 1 {
                writeln!(f)?
            }

            for col in 0..self.width() {
                if col != 0 {
                    write!(f, " ")?
                }

                match self.get_cell(col, row) {
                    Some(disk) => write!(f, "{}", disk)?,
                    None => write!(f, ".")?,
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_size_of_standard_board_is_16_bytes() {
        assert_eq!(size_of::<Board<7, 6>>(), 16);
    }

    #[test]
    fn test_new_board_is_empty() {
        let board = Board::<7, 6>::new();
        assert!(board.is_empty());

        for row in 0..board.height() {
            for col in 0..board.width() {
                assert!(board.get_cell(col, row).is_none())
            }
        }
    }

    #[test]
    fn test_() {
        let mut board = Board::<7, 6>::new();
        let _ = board.play(3).unwrap();
        let _ = board.play(3).unwrap();
        let _ = board.play(3).unwrap();

        assert_eq!(board.get_cell(3, 0), Some(Disk::X));
        assert_eq!(board.get_cell(3, 1), Some(Disk::O));
        assert_eq!(board.get_cell(3, 2), Some(Disk::X));
    }

    #[test]
    #[should_panic(expected = "column out of bounds")]
    #[cfg(debug_assertions)]
    fn test_get_disk_column_out_of_bounds() {
        let board = Board::<7, 6>::new();
        let _ = board.get_cell(7, 0);
    }

    #[test]
    #[should_panic(expected = "row out of bounds")]
    #[cfg(debug_assertions)]
    fn test_get_disk_row_out_of_bounds() {
        let board = Board::<7, 6>::new();
        let _ = board.get_cell(0, 6);
    }

    #[test]
    fn test_cell_mask() {
        assert_eq!(
            BitBoard::<7, 6>::cell_mask(0, 0),
            0b0000000_0000000_0000000_0000000_0000000_0000000_0000001
        );
        assert_eq!(
            BitBoard::<7, 6>::cell_mask(6, 5),
            0b0100000_0000000_0000000_0000000_0000000_0000000_0000000
        );
    }

    #[test]
    fn test_column_mask() {
        assert_eq!(
            BitBoard::<7, 6>::column_mask(0),
            0b0000000_0000000_0000000_0000000_0000000_0000000_0111111
        );
        assert_eq!(
            BitBoard::<7, 6>::column_mask(6),
            0b0111111_0000000_0000000_0000000_0000000_0000000_0000000
        );
    }

    #[test]
    fn test_bottom_mask() {
        assert_eq!(
            BitBoard::<7, 6>::bottom_mask(),
            0b0000001_0000001_0000001_0000001_0000001_0000001_0000001
        );
    }

    #[test]
    fn test_board_mask() {
        assert_eq!(
            BitBoard::<7, 6>::board_mask(),
            0b0111111_0111111_0111111_0111111_0111111_0111111_0111111
        );
    }
}
