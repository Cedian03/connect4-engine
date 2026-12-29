/// Primitive integer used as a position key.
///
/// `index` maps a full key to a slot in a table of odd-prime `size`. The
/// opening book relies on that prime size for its CRT check.
pub trait TableKey: Copy {
    fn index(self, size: usize) -> usize;

    /// Hashes the key into a power-of-two table of `2^log_size` slots.
    fn hash_index(self, log_size: u32) -> usize;
}

// Key reduction runs in native `usize`. Reject non-64-bit targets at compile
// time instead of truncating keys.
const _: () = assert!(usize::BITS == 64);

const HASH_MULTIPLIER: u64 = 0x9E37_79B9_7F4A_7C15;

#[inline(always)]
fn hash_u64(value: u64, log_size: u32) -> usize {
    let hash = value
        .wrapping_mul(HASH_MULTIPLIER)
        .wrapping_shr(64 - log_size);
    (hash & ((1u64 << log_size) - 1)) as usize
}

macro_rules! impl_table_key {
    ($key:ty, $wide:ty) => {
        impl TableKey for $key {
            #[inline(always)]
            fn index(self, size: usize) -> usize {
                ((self as $wide) % (size as $wide)) as usize
            }

            #[inline(always)]
            fn hash_index(self, log_size: u32) -> usize {
                hash_u64(self as u64, log_size)
            }
        }
    };
}

impl_table_key!(u8, usize);
impl_table_key!(u16, usize);
impl_table_key!(u32, usize);
impl_table_key!(u64, usize);

impl TableKey for u128 {
    #[inline(always)]
    fn index(self, size: usize) -> usize {
        (self % (size as u128)) as usize
    }

    #[inline(always)]
    fn hash_index(self, log_size: u32) -> usize {
        hash_u64((self as u64) ^ ((self >> 64) as u64), log_size)
    }
}
