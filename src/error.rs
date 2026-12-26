use crate::solver::BookError;

/// Result type returned by this crate's operations.
pub type Result<T> = core::result::Result<T, Error>;

/// Errors returned by board, solver, and opening book operations.
#[derive(thiserror::Error, Debug)]
pub enum Error {
    /// A column character is not valid for this board.
    #[error("invalid column `{0}`")]
    InvalidColumn(char),
    /// A column index is outside the board width.
    #[error("column `{0}` is out of bounds")]
    ColumnOutOfBounds(usize),
    /// A column is already full.
    #[error("column `{0}` is full")]
    ColumnIsFull(usize),
    /// The game already has a winner.
    #[error("game is already over")]
    GameOver,
    /// An opening book error.
    #[error(transparent)]
    Book(#[from] BookError),
}
