// Packed so a lookup reads one adjacent key/value pair instead of touching two
// arrays. Exact entry sizes are pinned by the layout test.
#[derive(Clone, Copy, Default)]
#[repr(C, packed)]
pub(super) struct Entry<K> {
    pub(super) key: K,
    pub(super) val: i8,
}

pub(super) fn table_size(log_size: usize) -> usize {
    next_prime(1 << log_size)
}

pub(super) fn table_size_at_least(size: usize) -> usize {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_entry_layout_is_compact() {
        assert_eq!(std::mem::size_of::<Entry<u8>>(), 2);
        assert_eq!(std::mem::size_of::<Entry<u16>>(), 3);
        assert_eq!(std::mem::size_of::<Entry<u32>>(), 5);
        assert_eq!(std::mem::size_of::<Entry<u64>>(), 9);
        assert_eq!(std::mem::size_of::<Entry<u128>>(), 17);
    }
}
