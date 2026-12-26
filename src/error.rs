use crate::solver::BookError;

pub type Result<T> = core::result::Result<T, Error>;

#[derive(thiserror::Error, Debug)]
pub enum Error {
    #[error("invalid column `{0}`")]
    InvalidColumn(char),
    #[error("column `{0}` is out of bounds")]
    ColumnOutOfBounds(usize),
    #[error("column `{0}` is full")]
    ColumnIsFull(usize),
    #[error("game is already over")]
    GameOver,
    #[error(transparent)]
    Book(#[from] BookError),
}
