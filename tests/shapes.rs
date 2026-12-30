use connect4_engine::{Board, BoardShape};

fn assert_shape<const W: usize, const H: usize>()
where
    Board<W, H>: BoardShape,
{
}

#[test]
fn boundary_shapes_are_supported() {
    assert_shape::<4, 4>();
    assert_shape::<25, 4>();
    assert_shape::<4, 31>();
    assert_shape::<8, 7>();
}

#[test]
fn bitmask_widths_follow_shape_boundaries() {
    // Smallest supported boards use u32 bitmasks.
    assert_eq!(size_of::<Board<4, 4>>(), 8);
    assert_eq!(size_of::<Board<5, 4>>(), 8);
    assert_eq!(size_of::<Board<4, 5>>(), 8);

    // Above 32 bits the bitmask becomes u64.
    assert_eq!(size_of::<Board<7, 4>>(), 16);
    assert_eq!(size_of::<Board<8, 7>>(), 16);

    // Above 64 bits the bitmask becomes u128.
    assert_eq!(size_of::<Board<9, 7>>(), 32);
    assert_eq!(size_of::<Board<13, 4>>(), 32);
    assert_eq!(size_of::<Board<25, 4>>(), 32);
    assert_eq!(size_of::<Board<4, 31>>(), 32);
}
