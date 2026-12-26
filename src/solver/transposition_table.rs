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
    partial_key_mask: u32,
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
    pub fn new(log_size: usize) -> Self {
        let size = table_size(log_size);

        Self {
            entries: vec![Entry::default(); size],
            partial_key_mask: u32::MAX,
            size,
        }
    }

    pub fn from_parts(keys: Vec<K>, vals: Vec<i8>, partial_key_mask: u32) -> Self {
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

    pub fn clear(&mut self) {
        self.entries.fill(Entry::default());
    }

    #[inline]
    pub fn get<T: TableKey>(&self, key: T) -> Option<i32> {
        self.get_index(key, key.index(self.size))
    }

    #[inline]
    pub fn get_index<T: TableKey>(&self, key: T, i: usize) -> Option<i32> {
        let partial_key = K::from_partial(key.partial(self.partial_key_mask));
        let entry = &self.entries[i];
        let stored_key: K = entry.key;
        let val: i8 = entry.val;
        (stored_key == partial_key)
            .then_some(val as i32)
            .filter(|&v| v != 0)
    }

    #[inline]
    pub fn put_index<T: TableKey>(&mut self, key: T, i: usize, val: i8) {
        let partial_key = K::from_partial(key.partial(self.partial_key_mask));
        let entry = &mut self.entries[i];
        entry.key = partial_key;
        entry.val = val;
    }

    #[inline]
    pub fn index<T: TableKey>(&self, key: T) -> usize {
        key.index(self.size)
    }

    #[inline]
    pub fn prefetch_index(&self, i: usize) {
        prefetch_read(self.entries.as_ptr().wrapping_add(i));
    }
}

pub fn table_size(log_size: usize) -> usize {
    next_prime(1 << log_size)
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
}
