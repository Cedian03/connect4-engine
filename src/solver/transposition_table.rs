use std::fmt;

use crate::key::{PartialKey, TableKey};

// Keep key and value adjacent (5 bytes for `u32` keys) so a lookup touches
// one cache line instead of two separate arrays.
#[derive(Clone, Copy, Default)]
#[repr(C, packed)]
struct Entry<K> {
    key: K,
    val: i8,
}

// Partial key + prime index is collision-free only while full keys stay below
// `size * 2^(8 * sizeof(K))`; solver uses u32 partial keys (safe for 7x6 u64
// keys, not guaranteed for larger boards), opening book uses u8 keys validated
// against the table size.
pub struct TranspositionTable<const W: usize, const H: usize, K: PartialKey = u32> {
    entries: Vec<Entry<K>>,
    partial_key_mask: u64,
    size: usize,
}

impl<const W: usize, const H: usize, K: PartialKey> fmt::Debug for TranspositionTable<W, H, K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TranspositionTable")
            .field("size", &self.size)
            .field("partial_key_mask", &self.partial_key_mask)
            .finish()
    }
}

impl<const W: usize, const H: usize, K: PartialKey> TranspositionTable<W, H, K> {
    pub fn from_parts(keys: Vec<K>, vals: Vec<i8>, partial_key_mask: u64) -> Self {
        assert!(keys.len() == vals.len());
        let size = keys.len();
        let entries = keys
            .into_iter()
            .zip(vals)
            .map(|(key, val)| Entry { key, val })
            .collect();

        Self {
            size,
            entries,
            partial_key_mask,
        }
    }

    #[inline(always)]
    pub fn get<T: TableKey>(&self, key: T) -> Option<i32> {
        self.get_index(key, key.index(self.size))
    }

    #[inline(always)]
    pub fn get_index<T: TableKey>(&self, key: T, i: usize) -> Option<i32> {
        let partial_key = K::from_partial(key.partial(self.partial_key_mask));
        let entry = &self.entries[i];
        let stored_key: K = entry.key;
        let val: i8 = entry.val;
        (stored_key == partial_key)
            .then_some(val as i32)
            .filter(|&v| v != 0)
    }
}

/// Ply-partitioned transposition table in one contiguous allocation.
pub struct PlyTable<const W: usize, const H: usize> {
    entries: Vec<Entry<u64>>,
    partition_size: usize,
    partitioned: bool,
}

impl<const W: usize, const H: usize> fmt::Debug for PlyTable<W, H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let partitions = if self.partitioned {
            self.entries.len() / self.partition_size
        } else {
            1
        };
        f.debug_struct("PlyTable")
            .field("partitions", &partitions)
            .field("partitioned", &self.partitioned)
            .field("entries_per_partition", &self.partition_size)
            .finish()
    }
}

impl<const W: usize, const H: usize> PlyTable<W, H> {
    const KEY_BITS: usize = W * (H + 1);
    const PARTITION_LOG: usize = 14;

    pub fn new(log_size: usize) -> Self {
        let count = W.saturating_mul(H).saturating_sub(2).max(1);
        let partitioned = count > 1 && Self::KEY_BITS <= 64;
        let partition_size = if partitioned {
            table_size_at_least(1 << Self::PARTITION_LOG)
        } else {
            table_size(log_size)
        };
        let total = if partitioned {
            partition_size * count
        } else {
            partition_size
        };

        Self {
            entries: vec![Entry::default(); total],
            partition_size,
            partitioned,
        }
    }

    #[inline(always)]
    fn slot(&self, ply: usize, i: usize) -> usize {
        if self.partitioned {
            ply * self.partition_size + i
        } else {
            i
        }
    }

    pub fn clear(&mut self) {
        self.entries.fill(Entry::default());
    }

    #[inline(always)]
    pub fn index<T: TableKey>(&self, key: T, _ply: usize) -> usize {
        key.index(self.partition_size)
    }

    #[inline(always)]
    pub fn get_index<T: TableKey>(&self, key: T, ply: usize, i: usize) -> Option<i32> {
        let entry = &self.entries[self.slot(ply, i)];
        let stored_key: u64 = entry.key;
        let val: i8 = entry.val;
        let partial_key = key.partial(u64::MAX);
        (stored_key == partial_key)
            .then_some(val as i32)
            .filter(|&v| v != 0)
    }

    #[inline(always)]
    pub fn put_index<T: TableKey>(&mut self, key: T, ply: usize, i: usize, val: i8) {
        let slot = self.slot(ply, i);
        let entry = &mut self.entries[slot];
        entry.key = key.partial(u64::MAX);
        entry.val = val;
    }

    #[inline(always)]
    pub fn prefetch_index(&self, ply: usize, i: usize) {
        let slot = self.slot(ply, i);
        prefetch_read(self.entries.as_ptr().wrapping_add(slot));
    }
}

pub fn table_size(log_size: usize) -> usize {
    next_prime(1 << log_size)
}

pub fn table_size_at_least(size: usize) -> usize {
    next_prime(size.max(3))
}

fn next_prime(n: usize) -> usize {
    if has_factor(n, 2, n) {
        next_prime(n + 1)
    } else {
        n
    }
}

fn has_factor(n: usize, min: usize, max: usize) -> bool {
    if min * min > n {
        false
    } else if min + 1 >= max {
        n.is_multiple_of(min)
    } else {
        has_factor(n, min, med(min, max)) || has_factor(n, med(min, max), max)
    }
}

fn med(min: usize, max: usize) -> usize {
    min + (max - min) / 2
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
    fn test_entry_layout_is_compact() {
        assert_eq!(std::mem::size_of::<Entry<u32>>(), 5);
        assert_eq!(std::mem::size_of::<Entry<u8>>(), 2);
    }

    #[test]
    fn test_ply_table_partitions_full_keys() {
        let table = PlyTable::<7, 6>::new(24);
        assert!(table.partitioned);
        assert_eq!(table.partition_size, table_size_at_least(1 << 14));
        assert_eq!(table.entries.len(), table.partition_size * (7 * 6 - 2));
    }

    #[test]
    fn test_ply_table_large_board_fallback() {
        let table = PlyTable::<8, 8>::new(24);
        assert!(!table.partitioned);
        assert_eq!(table.entries.len(), table_size(24));
        assert_eq!(table.partition_size, table_size(24));
    }

    #[test]
    fn test_ply_table_roundtrip_per_partition() {
        let mut table = PlyTable::<7, 6>::new(24);
        let key = 0x1234_5678_09ab_u64;
        for ply in [15, 31, 39] {
            let i = table.index(key, ply);
            table.put_index(key, ply, i, 42);
            assert_eq!(table.get_index(key, ply, i), Some(42));
        }
        assert_eq!(table.get_index(key, 16, table.index(key, 16)), None);
    }
}
