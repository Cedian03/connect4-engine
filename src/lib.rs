pub mod util;

mod board;
mod error;
mod key;
mod solver;

pub use board::magic::{AsBitBoard, BitMask, BitMaskOps};
pub use board::{Board, Disk};
pub use error::{Error, Result};
pub use solver::{BookError, OpeningBook, Solver};

pub type DefaultBoard = Board<7, 6>;
