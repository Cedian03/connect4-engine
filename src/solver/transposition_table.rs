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
    #[inline(always)]
    pub fn new(log_size: usize) -> Self {
        Self::with_size(table_size(log_size))
    }

    #[inline(always)]
    pub fn with_size(size: usize) -> Self {
        Self {
            entries: vec![Entry::default(); size],
            partial_key_mask: u64::MAX,
            size,
        }
    }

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
    pub fn clear(&mut self) {
        self.entries.fill(Entry::default());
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

    #[inline(always)]
    pub fn put_index<T: TableKey>(&mut self, key: T, i: usize, val: i8) {
        let partial_key = K::from_partial(key.partial(self.partial_key_mask));
        let entry = &mut self.entries[i];
        entry.key = partial_key;
        entry.val = val;
    }

    #[inline(always)]
    pub fn index<T: TableKey>(&self, key: T) -> usize {
        key.index(self.size)
    }

    #[inline(always)]
    pub fn prefetch_index(&self, i: usize) {
        prefetch_read(self.entries.as_ptr().wrapping_add(i));
    }
}

/// Experimental ply-partitioned table with full 64-bit keys for cachefitting.
pub struct PlyTable<const W: usize, const H: usize> {
    tables: Vec<TranspositionTable<W, H, u64>>,
    partitioned: bool,
}

impl<const W: usize, const H: usize> fmt::Debug for PlyTable<W, H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let size = self.tables.first().map_or(0, |table| table.size);
        f.debug_struct("PlyTable")
            .field("partitions", &self.tables.len())
            .field("partitioned", &self.partitioned)
            .field("entries_per_partition", &size)
            .finish()
    }
}

impl<const W: usize, const H: usize> PlyTable<W, H> {
    const KEY_BITS: usize = W * (H + 1);
    const PARTITION_LOG: usize = 14;

    pub fn new(log_size: usize) -> Self {
        let count = W.saturating_mul(H).saturating_sub(2).max(1);
        let partitioned = count > 1 && Self::KEY_BITS <= 64;

        let tables = if partitioned {
            let size = table_size_at_least(1 << Self::PARTITION_LOG);
            (0..count)
                .map(|_| TranspositionTable::with_size(size))
                .collect()
        } else {
            vec![TranspositionTable::<W, H, u64>::new(log_size)]
        };

        Self {
            tables,
            partitioned,
        }
    }

    #[inline(always)]
    fn table(&self, ply: usize) -> &TranspositionTable<W, H, u64> {
        if self.partitioned {
            &self.tables[ply]
        } else {
            &self.tables[0]
        }
    }

    #[inline(always)]
    fn table_mut(&mut self, ply: usize) -> &mut TranspositionTable<W, H, u64> {
        if self.partitioned {
            &mut self.tables[ply]
        } else {
            &mut self.tables[0]
        }
    }

    pub fn clear(&mut self) {
        for table in &mut self.tables {
            table.clear();
        }
    }

    #[inline(always)]
    pub fn index<T: TableKey>(&self, key: T, ply: usize) -> usize {
        self.table(ply).index(key)
    }

    #[inline(always)]
    pub fn get_index<T: TableKey>(&self, key: T, ply: usize, i: usize) -> Option<i32> {
        self.table(ply).get_index(key, i)
    }

    #[inline(always)]
    pub fn put_index<T: TableKey>(&mut self, key: T, ply: usize, i: usize, val: i8) {
        self.table_mut(ply).put_index(key, i, val);
    }

    #[inline(always)]
    pub fn prefetch_index(&self, ply: usize, i: usize) {
        self.table(ply).prefetch_index(i);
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
        assert_eq!(table.tables.len(), 7 * 6 - 2);
        assert_eq!(table.tables[0].size, table_size_at_least(1 << 14));
    }

    #[test]
    fn test_ply_table_large_board_fallback() {
        let table = PlyTable::<8, 8>::new(24);
        assert!(!table.partitioned);
        assert_eq!(table.tables.len(), 1);
        assert_eq!(table.tables[0].size, table_size(24));
    }
}
