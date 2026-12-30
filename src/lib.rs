//! Connect 4 solver using bitboards, alpha-beta search, transposition tables,
//! and an opening book.
//!
//! Positions are represented by [`Board`], with [`DefaultBoard`] as the
//! standard 7x6 board. Supported boards satisfy `W >= 4`, `H >= 4`, and
//! `W * (H + 1) <= 128`. See [`BoardShape`] for details.
//!
//! Solver scores are from the side-to-move perspective: positive for wins,
//! zero for draws, and negative for losses.
//!
//! Board and solver operations return [`Result`]. Opening-book loading returns
//! [`BookError`] instead.

#![warn(missing_docs)]

mod board;
mod error;
mod key;
mod solver;
mod util;

pub use board::shapes::BoardShape;
pub use board::{Board, Disk};
pub use error::{Error, Result};
pub use solver::{BookError, BookFormatError, OpeningBook, Solver};
pub use util::{char_to_col, col_to_char};

/// Convenience alias for the standard 7x6 board.
pub type DefaultBoard = Board<7, 6>;
