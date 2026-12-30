use std::fmt;
use std::num::NonZeroUsize;

use crate::board::magic::BitMask;
use crate::key::TableKey;
use crate::{Board, BoardShape};

use super::table::Entry;

/// Index of an entry inside one ply partition.
#[repr(transparent)]
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(super) struct TableIndex(NonZeroUsize);

impl TableIndex {
    #[inline(always)]
    const fn new(raw: usize) -> Self {
        match NonZeroUsize::new(raw.wrapping_add(1)) {
            Some(value) => Self(value),
            None => panic!("table index overflow"),
        }
    }

    #[inline(always)]
    fn get(self) -> usize {
        self.0.get() - 1
    }
}

/// Ply-partitioned transposition table in one contiguous allocation.
///
/// Each ply has its own partition of `2^log_size` entries. Entries store the
/// full board key, so index collisions are caught by comparison and no CRT
/// range constraint is needed.
pub struct PlyTable<const W: usize, const H: usize>
where
    Board<W, H>: BoardShape,
{
    entries: Vec<Entry<BitMask<W, H>, i16>>,
    partition_size: usize,
    log_size: u32,
}

impl<const W: usize, const H: usize> fmt::Debug for PlyTable<W, H>
where
    Board<W, H>: BoardShape,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let partitions = self.entries.len() / self.partition_size;
        f.debug_struct("PlyTable")
            .field("partitions", &partitions)
            .field("entries_per_partition", &self.partition_size)
            .finish()
    }
}

impl<const W: usize, const H: usize> PlyTable<W, H>
where
    Board<W, H>: BoardShape,
{
    pub fn new(log_size: usize) -> Self {
        assert!(
            log_size > 0 && log_size < usize::BITS as usize,
            "invalid table log size {log_size}"
        );
        let count = W.saturating_mul(H).saturating_sub(2).max(1);
        let partition_size = 1usize << log_size;
        let total = partition_size
            .checked_mul(count)
            .expect("ply table size overflow");

        Self {
            entries: vec![Entry::default(); total],
            partition_size,
            log_size: log_size as u32,
        }
    }

    #[inline(always)]
    fn slot(&self, ply: usize, index: TableIndex) -> usize {
        (ply << self.log_size) + index.get()
    }

    pub fn clear(&mut self) {
        self.entries.fill(Entry::default());
    }

    #[inline(always)]
    pub fn index(&self, key: BitMask<W, H>) -> TableIndex {
        TableIndex::new(key.hash_index(self.log_size))
    }

    #[inline(always)]
    pub fn get_index(&self, key: BitMask<W, H>, ply: usize, index: TableIndex) -> Option<i32> {
        let entry = &self.entries[self.slot(ply, index)];
        let stored_key = entry.key;
        let val: i16 = entry.val;
        (stored_key == key)
            .then_some(val as i32)
            .filter(|&v| v != 0)
    }

    #[inline(always)]
    pub fn put_index(&mut self, key: BitMask<W, H>, ply: usize, index: TableIndex, val: i16) {
        let slot = self.slot(ply, index);
        let entry = &mut self.entries[slot];
        entry.key = key;
        entry.val = val;
    }

    #[inline(always)]
    pub fn prefetch_index(&self, ply: usize, index: TableIndex) {
        let slot = self.slot(ply, index);
        prefetch_read(self.entries.as_ptr().wrapping_add(slot));
    }
}

#[inline(always)]
fn prefetch_read<T>(ptr: *const T) {
    #[cfg(target_arch = "x86_64")]
    // SAFETY: prefetch is a hint and never faults for any address.
    unsafe {
        core::arch::x86_64::_mm_prefetch(ptr.cast::<i8>(), core::arch::x86_64::_MM_HINT_T0);
    }
    #[cfg(not(target_arch = "x86_64"))]
    let _ = ptr;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_table_index_option_keeps_usize_size() {
        assert_eq!(
            std::mem::size_of::<Option<TableIndex>>(),
            std::mem::size_of::<usize>()
        );
    }

    #[test]
    fn test_ply_table_partition_count() {
        let table = PlyTable::<7, 6>::new(14);
        assert_eq!(table.partition_size, 1 << 14);
        assert_eq!(table.entries.len(), table.partition_size * (7 * 6 - 2));
    }

    #[test]
    #[should_panic(expected = "ply table size overflow")]
    fn test_ply_table_rejects_overflowing_size() {
        let _ = PlyTable::<7, 6>::new(63);
    }

    #[test]
    fn test_ply_table_uses_log_size_per_partition() {
        let table = PlyTable::<7, 6>::new(10);
        assert_eq!(table.partition_size, 1 << 10);
        assert_eq!(table.entries.len(), table.partition_size * (7 * 6 - 2));
    }

    #[test]
    fn test_ply_table_wide_board_stores_full_u128_key() {
        let mut table = PlyTable::<9, 7>::new(14);
        let key_b: BitMask<9, 7> = 0x1234;
        let key_a: BitMask<9, 7> = key_b + (1u128 << 64);
        assert_ne!(key_a, key_b);

        let i = table.index(key_a);
        table.put_index(key_a, 5, i, 7);
        assert_eq!(table.get_index(key_a, 5, i), Some(7));
        assert_eq!(table.get_index(key_b, 5, i), None);
    }

    #[test]
    fn test_ply_table_roundtrip_per_partition() {
        let mut table = PlyTable::<7, 6>::new(14);
        let key = 0x1234_5678_09ab_u64;
        for ply in [15, 31, 39] {
            let i = table.index(key);
            table.put_index(key, ply, i, 42);
            assert_eq!(table.get_index(key, ply, i), Some(42));
        }
        assert_eq!(table.get_index(key, 16, table.index(key)), None);
    }
}
