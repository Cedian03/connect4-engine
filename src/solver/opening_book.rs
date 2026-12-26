use std::fmt;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::board::{magic::*, BitBoard, Board};

use super::transposition_table::{table_size, TranspositionTable};
use super::Solver;

pub struct OpeningBook<const W: usize, const H: usize> {
    table: TranspositionTable<W, H>,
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
    Board<W, H>: AsBitBoard,
{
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

        //  TODO: individual error messages
        if width != W {
            return Err(BookError::InvalidHeader);
        }
        if height != H {
            return Err(BookError::InvalidHeader);
        }
        if depth > W * H {
            return Err(BookError::InvalidHeader);
        }
        if key_size != 1 {
            return Err(BookError::InvalidHeader);
        }
        if val_size != 1 {
            return Err(BookError::InvalidHeader);
        }
        if log_size > 40 || log_size >= usize::BITS as usize {
            return Err(BookError::InvalidHeader);
        }

        let file_len = f.metadata()?.len();
        let min_size = 1u64 << log_size;
        let min_file_len = 6 + min_size * (key_size + val_size) as u64;
        if file_len < min_file_len {
            return Err(BookError::InvalidHeader);
        }

        let size = table_size(log_size);

        let key_bytes = key_size * size;
        let val_bytes = val_size * size;
        let expected_file_len = 6 + size as u64 * (key_size + val_size) as u64;
        if file_len != expected_file_len {
            return Err(BookError::InvalidHeader);
        }

        let mut buf = vec![0; usize::max(key_bytes, val_bytes)];

        let key_view = &mut buf[0..key_bytes];
        f.read_exact(key_view)?;
        let keys = key_view.iter().map(|x| *x as u32).collect();

        let val_view = &mut buf[0..val_bytes];
        f.read_exact(val_view)?;
        let vals = val_view.iter().map(|x| *x as i8).collect();

        let partial_key_mask = (1u32 << (8 * key_size)) - 1;

        Ok(Self {
            table: TranspositionTable::from_parts(keys, vals, partial_key_mask),
            depth,
        })
    }

    pub fn get(&self, p: &Board<W, H>) -> Option<i32> {
        self.get_position(p.bitboard())
    }

    pub(crate) fn get_position(&self, p: &BitBoard<W, H>) -> Option<i32> {
        (p.half_turn() <= self.depth as i32)
            .then(|| self.table.get(p.key_3()))
            .flatten()
            .map(|val| val + Solver::<W, H>::MIN_SCORE - 1)
    }

    pub fn depth(&self) -> usize {
        self.depth
    }
}

#[derive(thiserror::Error, Debug)]
pub enum BookError {
    #[error(transparent)]
    IO(#[from] std::io::Error),
    #[error("invalid header")]
    InvalidHeader,
}
