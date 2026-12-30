use crate::Board;

use super::{BoardShape, Storage};

connect4_engine_macro::impl_board_shapes!(Board, Storage, BoardShape);
