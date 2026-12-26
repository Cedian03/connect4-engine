pub mod magic;

mod bit_board;
mod board;
mod disk;

pub(crate) use bit_board::BitBoard;
pub use board::Board;
pub use disk::Disk;
