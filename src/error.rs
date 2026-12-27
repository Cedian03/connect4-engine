/// Result type returned by board and solver operations.
pub type Result<T> = core::result::Result<T, Error>;

/// Errors returned by board and solver operations.
///
/// Opening-book loading returns [`BookError`](crate::BookError) instead.
#[non_exhaustive]
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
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
    /// The game already has a winner or the board is full.
    #[error("game is already over")]
    GameOver,
    /// The position already contains a winning alignment and cannot be solved.
    #[error("position already has a winner")]
    PositionAlreadyWon,
}
