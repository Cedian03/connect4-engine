pub trait TableKey: Copy {
    fn index(self, size: usize) -> usize;
    fn partial(self, mask: u64) -> u64;
}

macro_rules! impl_table_key {
    ($key:ty, $wide:ty) => {
        impl TableKey for $key {
            fn index(self, size: usize) -> usize {
                ((self as $wide) % (size as $wide)) as usize
            }

            fn partial(self, mask: u64) -> u64 {
                (self as u64) & mask
            }
        }
    };
}

impl_table_key!(u8, usize);
impl_table_key!(u16, usize);
impl_table_key!(u32, usize);
impl_table_key!(u64, u64);
impl_table_key!(u128, u128);

pub trait PartialKey: Copy + Default + PartialEq {
    fn from_partial(partial: u64) -> Self;
}

impl PartialKey for u8 {
    fn from_partial(partial: u64) -> Self {
        partial as u8
    }
}

impl PartialKey for u16 {
    fn from_partial(partial: u64) -> Self {
        partial as u16
    }
}

impl PartialKey for u32 {
    fn from_partial(partial: u64) -> Self {
        partial as u32
    }
}

impl PartialKey for u64 {
    fn from_partial(partial: u64) -> Self {
        partial
    }
}
