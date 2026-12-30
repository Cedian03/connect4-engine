use std::fmt;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::board::{shapes::*, BitBoard, Board};
use crate::key::TableKey;

use super::table::{table_size, Entry};
use super::Solver;

const BOOK_KEY_SIZE: usize = 1;
const BOOK_VALUE_SIZE: usize = 1;
const MAX_BOOK_LOG_SIZE: usize = 40;

// Accepted books keep keys below `table_size * 256` (required for the CRT
// check). The table-size limit plus a one-byte partial key bounds that range
// below `2^MAX_BOOK_KEY_RANGE_BITS`. The base-3 accumulator can reach 3x the
// final key; the assertion below proves that still fits in `u64`.
const MAX_BOOK_KEY_RANGE_BITS: usize = MAX_BOOK_LOG_SIZE + 1 + 8 * BOOK_KEY_SIZE;
const MAX_BOOK_KEY_3_INTERMEDIATE: u128 = 3 * (1u128 << MAX_BOOK_KEY_RANGE_BITS);
const _: () = assert!(MAX_BOOK_KEY_3_INTERMEDIATE <= u64::MAX as u128);

// A lookup matches the slot (`key % table_size`) and an 8-bit partial key.
// The odd-prime table size is coprime with 256, so by CRT the pair is unique
// for keys below `table_size * 256`; `OpeningBook::open` enforces that range.
struct BookTable {
    entries: Vec<Entry<u8, i8>>,
}

impl fmt::Debug for BookTable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BookTable")
            .field("size", &self.entries.len())
            .finish()
    }
}

impl BookTable {
    fn from_parts(keys: Vec<u8>, vals: Vec<i8>) -> Self {
        assert!(keys.len() == vals.len());
        let entries = keys
            .into_iter()
            .zip(vals)
            .map(|(key, val)| Entry { key, val })
            .collect();

        Self { entries }
    }

    #[inline(always)]
    fn get(&self, key: u64) -> Option<i32> {
        let entry = &self.entries[key.index(self.entries.len())];
        let stored_key: u8 = entry.key;
        let val: i8 = entry.val;
        (stored_key == key as u8)
            .then_some(val as i32)
            .filter(|&v| v != 0)
    }
}

/// Precomputed opening-book positions for `W`x`H` boards.
///
/// Supported boards satisfy `W >= 4`, `H >= 4`, and `W * (H + 1) <= 128`.
/// See [`BoardShape`](crate::BoardShape) for details.
///
/// Lookups rely on the validated key range and the book table's CRT check.
pub struct OpeningBook<const W: usize, const H: usize> {
    table: BookTable,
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
        if key_size != BOOK_KEY_SIZE {
            return Err(BookFormatError::UnsupportedKeySize(key_size).into());
        }
        if val_size != BOOK_VALUE_SIZE {
            return Err(BookFormatError::UnsupportedValueSize(val_size).into());
        }
        if log_size > MAX_BOOK_LOG_SIZE || log_size >= usize::BITS as usize {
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

        // `key_3` stays below this bound; CRT lookups need keys below
        // `size * 256`.
        let max_key = 3u128
            .checked_pow((depth + W - 1) as u32)
            .ok_or(BookFormatError::InvalidDepth { depth })?;
        let key_range = size as u128 * (1u128 << (8 * key_size));
        if max_key > key_range {
            return Err(BookFormatError::InvalidKeyRange { max_key, key_range }.into());
        }
        // next_prime(n) < 2n keeps accepted keys below this bound, which is
        // what makes the u64 conversion safe.
        debug_assert!(max_key < (1u128 << MAX_BOOK_KEY_RANGE_BITS));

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

        Ok(Self {
            table: BookTable::from_parts(keys, vals),
            depth,
        })
    }

    /// Returns the decoded score for `p` from the side-to-move perspective.
    pub fn get(&self, p: &Board<W, H>) -> Option<i32> {
        self.get_position(p.bitboard())
    }

    pub(crate) fn get_position(&self, p: &BitBoard<W, H>) -> Option<i32> {
        if p.half_turn() > self.depth as i32 {
            return None;
        }
        // `open` guarantees this conversion fits in `u64`.
        let key = p
            .key_3::<u64>()
            .expect("validated opening book key must fit in u64");
        self.table
            .get(key)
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
