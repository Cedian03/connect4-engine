/// Primitive integer used as a position key.
///
/// `index` maps a full key to a slot in a table of odd-prime `size`. The
/// opening book relies on that prime size for its CRT check.
pub trait TableKey: Copy {
    fn index(self, size: usize) -> usize;
}

// Key reduction runs in native `usize`. Reject non-64-bit targets at compile
// time instead of truncating keys.
const _: () = assert!(usize::BITS == 64);

macro_rules! impl_table_key {
    ($key:ty, $wide:ty) => {
        impl TableKey for $key {
            fn index(self, size: usize) -> usize {
                ((self as $wide) % (size as $wide)) as usize
            }
        }
    };
}

impl_table_key!(u8, usize);
impl_table_key!(u16, usize);
impl_table_key!(u32, usize);
impl_table_key!(u64, usize);
impl_table_key!(u128, u128);
