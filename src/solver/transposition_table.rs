use std::fmt;

use crate::key::{PartialKey, TableKey};

// Partial key + prime index is collision-free only while full keys stay below
// `size * 2^(8 * sizeof(K))`; solver uses u32 partial keys (safe for 7x6 u64
// keys, not guaranteed for larger boards), opening book uses u8 keys validated
// against the table size.
pub struct TranspositionTable<const W: usize, const H: usize, K: PartialKey = u32> {
    keys: Vec<K>,
    vals: Vec<i8>,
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
            keys: vec![K::default(); size],
            vals: vec![0; size],
            partial_key_mask: u32::MAX,
            size,
        }
    }

    pub fn from_parts(keys: Vec<K>, vals: Vec<i8>, partial_key_mask: u32) -> Self {
        assert!(keys.len() == vals.len());

        Self {
            size: keys.len(),
            keys,
            vals,
            partial_key_mask,
        }
    }

    pub fn clear(&mut self) {
        self.keys.iter_mut().for_each(|x| *x = K::default());
        self.vals.iter_mut().for_each(|x| *x = 0);
    }

    pub fn get<T: TableKey>(&self, key: T) -> Option<i32> {
        let i = key.index(self.size);
        let partial_key = K::from_partial(key.partial(self.partial_key_mask));
        (self.keys[i] == partial_key)
            .then(|| self.vals[i] as i32)
            .filter(|&v| v != 0)
    }

    pub fn put<T: TableKey>(&mut self, key: T, val: i8) {
        let i = key.index(self.size);
        let partial_key = K::from_partial(key.partial(self.partial_key_mask));
        self.keys[i] = partial_key;
        self.vals[i] = val;
    }
}

pub fn table_size(log_size: usize) -> usize {
    next_prime(1 << log_size)
}

fn next_prime(n: usize) -> usize {
    if has_factor(n, 2, n) {
        return next_prime(n + 1);
    } else {
        return n;
    }
}

fn has_factor(n: usize, min: usize, max: usize) -> bool {
    if min * min > n {
        return false;
    } else {
        if min + 1 >= max {
            return n % min == 0;
        } else {
            return has_factor(n, min, med(min, max)) || has_factor(n, med(min, max), max);
        }
    }
}

fn med(min: usize, max: usize) -> usize {
    return min + (max - min) / 2;
}
