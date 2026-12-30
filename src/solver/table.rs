// Packed so a lookup reads one adjacent key/value pair instead of touching two
// arrays. Exact entry sizes are pinned by the layout test.
#[derive(Clone, Copy, Default)]
#[repr(C, packed)]
pub(super) struct Entry<K, V> {
    pub(super) key: K,
    pub(super) val: V,
}

pub(super) fn table_size(log_size: usize) -> usize {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_entry_layout_is_compact() {
        assert_eq!(std::mem::size_of::<Entry<u8, i16>>(), 3);
        assert_eq!(std::mem::size_of::<Entry<u16, i16>>(), 4);
        assert_eq!(std::mem::size_of::<Entry<u32, i16>>(), 6);
        assert_eq!(std::mem::size_of::<Entry<u64, i16>>(), 10);
        assert_eq!(std::mem::size_of::<Entry<u128, i16>>(), 18);
        assert_eq!(std::mem::size_of::<Entry<u8, i8>>(), 2);
    }
}
