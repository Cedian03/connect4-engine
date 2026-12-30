//! Board-shape trait bounds and bitmask width selection.
//!
//! The `connect4-engine-macro` crate generates the `Storage` and `BoardShape`
//! implementations for every supported `Board<W, H>` shape.

use std::{fmt::Debug, ops};

use num_traits::{AsPrimitive, ConstZero, NumAssign, PrimInt};

use crate::{key::TableKey, Board};

mod sealed {
    pub trait Storage {
        type BitMask: super::BitMaskOps;
    }
}

pub(crate) use sealed::Storage;

/// Marker trait for board dimensions supported by the bitboard implementation.
///
/// Supported boards satisfy `W >= 4`, `H >= 4`, and `W * (H + 1) <= 128`.
/// The implementations come from the `connect4-engine-macro` board shape
/// table; update that generator when this rule changes. This trait is sealed
/// and cannot be implemented outside this crate.
///
/// Unsupported shapes do not implement this trait:
///
/// ```compile_fail
/// # use connect4_engine::Board;
/// let _ = Board::<3, 4>::new();
/// ```
///
/// ```compile_fail
/// # use connect4_engine::Board;
/// let _ = Board::<26, 4>::new();
/// ```
///
/// ```compile_fail
/// # use connect4_engine::Board;
/// let _ = Board::<4, 32>::new();
/// ```
pub trait BoardShape: sealed::Storage {}

/// Integer bitmask type used by a `W`x`H` board.
pub(crate) type BitMask<const W: usize, const H: usize> = <Board<W, H> as Storage>::BitMask;

/// Primitive integer operations required by the bitboard implementation.
pub trait BitMaskOps:
    NumAssign
    + PrimInt
    + TableKey
    + ConstZero
    + From<u8>
    + AsPrimitive<u8>
    + AsPrimitive<u16>
    + AsPrimitive<u32>
    + AsPrimitive<u64>
    + AsPrimitive<u128>
    + AsPrimitive<usize>
    + ops::BitAndAssign
    + ops::BitOrAssign
    + ops::BitXorAssign
    + ops::ShlAssign
    + ops::ShlAssign<usize>
    + ops::ShrAssign
    + ops::ShrAssign<usize>
    + Debug
    + Default
{
    /// Returns `true` if the value is not zero.
    fn is_not_zero(&self) -> bool {
        !self.is_zero()
    }

    /// Returns the value as `u64`.
    #[inline(always)]
    fn as_u64(self) -> u64 {
        self.as_()
    }

    /// Converts a `u64` into this bitmask type.
    fn from_u64(value: u64) -> Self;
}

macro_rules! impl_bit_mask_ops {
    ($type:ty) => {
        impl BitMaskOps for $type {
            #[inline(always)]
            fn from_u64(value: u64) -> Self {
                value as $type
            }
        }
    };
}

impl_bit_mask_ops!(u32);
impl_bit_mask_ops!(u64);
impl_bit_mask_ops!(u128);

connect4_engine_macro::impl_board_shapes!(Board, Storage, BoardShape);
