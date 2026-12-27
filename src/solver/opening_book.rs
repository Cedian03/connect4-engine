use std::fmt;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::board::{magic::*, BitBoard, Board};

use super::transposition_table::{table_size, TranspositionTable};
use super::Solver;

/// Precomputed opening-book positions for `W`x`H` boards.
pub struct OpeningBook<const W: usize, const H: usize> {
    table: TranspositionTable<W, H, u8>,
    depth: usize,
}

impl<const W: usize, const H: usize> fmt::Debug for OpeningBook<W, H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpeningBook")
            .field("depth", &self.depth)
            .field("table", &self.table)
            .finish()
    }
}

impl<const W: usize, const H: usize> OpeningBook<W, H>
where
    Board<W, H>: BoardShape,
{
    /// Loads and validates an opening book file from `path`.
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self, BookError> {
        let mut f = File::open(path)?;

        let mut meta_buf = [0; 6];
        f.read_exact(&mut meta_buf)?;

        let width = meta_buf[0] as usize;
        let height = meta_buf[1] as usize;
        let depth = meta_buf[2] as usize;
        let key_size = meta_buf[3] as usize;
        let val_size = meta_buf[4] as usize;
        let log_size = meta_buf[5] as usize;

        if width != W {
            return Err(BookFormatError::WidthMismatch {
                expected: W,
                found: width,
            }
            .into());
        }
        if height != H {
            return Err(BookFormatError::HeightMismatch {
                expected: H,
                found: height,
            }
            .into());
        }
        if depth > W * H || 3u128.checked_pow((depth + W) as u32).is_none() {
            return Err(BookFormatError::InvalidDepth { depth }.into());
        }
        if key_size != 1 {
            return Err(BookFormatError::UnsupportedKeySize(key_size).into());
        }
        if val_size != 1 {
            return Err(BookFormatError::UnsupportedValueSize(val_size).into());
        }
        if log_size > 40 || log_size >= usize::BITS as usize {
            return Err(BookFormatError::InvalidTableLogSize(log_size).into());
        }

        let file_len = f.metadata()?.len();
        let min_size = 1u64 << log_size;
        let min_file_len = 6 + min_size * (key_size + val_size) as u64;
        if file_len < min_file_len {
            return Err(BookFormatError::FileTooSmall {
                expected: min_file_len,
                found: file_len,
            }
            .into());
        }

        let size = table_size(log_size);
        if size < 3 || size.is_multiple_of(2) {
            return Err(BookFormatError::InvalidTableLogSize(log_size).into());
        }

        let max_key = 3u128
            .checked_pow((depth + W - 1) as u32)
            .ok_or(BookFormatError::InvalidDepth { depth })?;
        let key_range = size as u128 * (1u128 << (8 * key_size));
        if max_key > key_range {
            return Err(BookFormatError::InvalidKeyRange { max_key, key_range }.into());
        }

        let key_bytes = key_size * size;
        let val_bytes = val_size * size;
        let expected_file_len = 6 + size as u64 * (key_size + val_size) as u64;
        if file_len != expected_file_len {
            return Err(BookFormatError::FileSizeMismatch {
                expected: expected_file_len,
                found: file_len,
            }
            .into());
        }

        let mut keys = vec![0u8; key_bytes];
        f.read_exact(&mut keys)?;

        let mut val_buf = vec![0u8; val_bytes];
        f.read_exact(&mut val_buf)?;
        let vals = val_buf.into_iter().map(|x| x as i8).collect();

        let partial_key_mask = (1u64 << (8 * key_size)) - 1;

        Ok(Self {
            table: TranspositionTable::from_parts(keys, vals, partial_key_mask),
            depth,
        })
    }

    /// Returns the decoded score for `p` from the side-to-move perspective.
    pub fn get(&self, p: &Board<W, H>) -> Option<i32> {
        self.get_position(p.bitboard())
    }

    pub(crate) fn get_position(&self, p: &BitBoard<W, H>) -> Option<i32> {
        // `open` validates depth, `u128` range, and CRT range, so keys within
        // `depth` are always `Some`.
        (p.half_turn() <= self.depth as i32)
            .then(|| p.key_3())
            .flatten()
            .and_then(|key| self.table.get(key))
            .map(|val| val + Solver::<W, H>::MIN_SCORE - 1)
    }

    /// Returns the maximum position depth stored in the book (in plies).
    pub fn depth(&self) -> usize {
        self.depth
    }
}

/// Errors returned while loading an opening book.
#[non_exhaustive]
#[derive(thiserror::Error, Debug)]
pub enum BookError {
    /// An I/O error occurred while reading the book file.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// The book header or metadata failed validation.
    #[error(transparent)]
    InvalidFormat(#[from] BookFormatError),
}

/// Specific opening-book header and metadata validation failures.
#[non_exhaustive]
#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookFormatError {
    /// The book width does not match the board width.
    #[error("book width {found} does not match board width {expected}")]
    WidthMismatch {
        /// Board width required by the loader.
        expected: usize,
        /// Width stored in the book header.
        found: usize,
    },
    /// The book height does not match the board height.
    #[error("book height {found} does not match board height {expected}")]
    HeightMismatch {
        /// Board height required by the loader.
        expected: usize,
        /// Height stored in the book header.
        found: usize,
    },
    /// The book depth is invalid for this board.
    #[error("invalid book depth {depth}")]
    InvalidDepth {
        /// Depth stored in the book header.
        depth: usize,
    },
    /// The book key size is unsupported.
    #[error("unsupported book key size {0} (expected 1)")]
    UnsupportedKeySize(usize),
    /// The book value size is unsupported.
    #[error("unsupported book value size {0} (expected 1)")]
    UnsupportedValueSize(usize),
    /// The table log size is invalid.
    #[error("invalid table log size {0}")]
    InvalidTableLogSize(usize),
    /// The file is too short for the declared table.
    #[error("book file is too short: expected at least {expected} bytes, found {found}")]
    FileTooSmall {
        /// Minimum valid file length in bytes.
        expected: u64,
        /// Actual file length in bytes.
        found: u64,
    },
    /// The stored key range exceeds the table capacity.
    #[error("book key range {key_range} is smaller than maximum key {max_key}")]
    InvalidKeyRange {
        /// Largest possible key for the declared depth.
        max_key: u128,
        /// Key capacity of the declared table.
        key_range: u128,
    },
    /// The file size does not match the declared table dimensions.
    #[error("book file size mismatch: expected {expected} bytes, found {found}")]
    FileSizeMismatch {
        /// Exact file length in bytes required by the header.
        expected: u64,
        /// Actual file length in bytes.
        found: u64,
    },
}
