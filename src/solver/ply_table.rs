use std::fmt;

use crate::board::magic::BitMask;
use crate::key::TableKey;
use crate::{Board, BoardShape};

use super::table::{table_size_at_least, Entry};

/// Ply-partitioned transposition table in one contiguous allocation.
///
/// Each ply has its own partition of roughly `2^log_size` entries. Entries
/// store the full board key, so index collisions are caught by comparison and
/// no CRT range constraint is needed.
pub struct PlyTable<const W: usize, const H: usize>
where
    Board<W, H>: BoardShape,
{
    entries: Vec<Entry<BitMask<W, H>>>,
    partition_size: usize,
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
        let count = W.saturating_mul(H).saturating_sub(2).max(1);
        let partition_size = table_size_at_least(1 << log_size);
        let total = partition_size * count;

        Self {
            entries: vec![Entry::default(); total],
            partition_size,
        }
    }

    #[inline(always)]
    fn slot(&self, ply: usize, i: usize) -> usize {
        ply * self.partition_size + i
    }

    pub fn clear(&mut self) {
        self.entries.fill(Entry::default());
    }

    #[inline(always)]
    pub fn index(&self, key: BitMask<W, H>) -> usize {
        key.index(self.partition_size)
    }

    #[inline(always)]
    pub fn get_index(&self, key: BitMask<W, H>, ply: usize, i: usize) -> Option<i32> {
        let entry = &self.entries[self.slot(ply, i)];
        let stored_key = entry.key;
        let val: i8 = entry.val;
        (stored_key == key)
            .then_some(val as i32)
            .filter(|&v| v != 0)
    }

    #[inline(always)]
    pub fn put_index(&mut self, key: BitMask<W, H>, ply: usize, i: usize, val: i8) {
        let slot = self.slot(ply, i);
        let entry = &mut self.entries[slot];
        entry.key = key;
        entry.val = val;
    }

    #[inline(always)]
    pub fn prefetch_index(&self, ply: usize, i: usize) {
        let slot = self.slot(ply, i);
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
    fn test_ply_table_partition_count() {
        let table = PlyTable::<7, 6>::new(14);
        assert_eq!(table.partition_size, table_size_at_least(1 << 14));
        assert_eq!(table.entries.len(), table.partition_size * (7 * 6 - 2));
    }

    #[test]
    fn test_ply_table_uses_log_size_per_partition() {
        let table = PlyTable::<7, 6>::new(10);
        assert_eq!(table.partition_size, table_size_at_least(1 << 10));
        assert_eq!(table.entries.len(), table.partition_size * (7 * 6 - 2));
    }

    #[test]
    fn test_ply_table_wide_board_stores_full_u128_key() {
        let mut table = PlyTable::<9, 7>::new(14);
        let partition_size = table.partition_size as u128;
        let key_b: BitMask<9, 7> = 0x1234;
        let key_a: BitMask<9, 7> = key_b + ((1u128 << 64) * partition_size);
        assert_ne!(key_a, key_b);
        assert_eq!(table.index(key_a), table.index(key_b));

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
