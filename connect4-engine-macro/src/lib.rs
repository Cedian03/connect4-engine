//! Internal procedural macros for `connect4_engine`.
//!
//! The crate is published only to satisfy Cargo's dependency rules for
//! `connect4_engine`. Publish it before `connect4_engine` and keep both
//! versions aligned.

#![warn(missing_docs)]

use proc_macro::{TokenStream, TokenTree};
use std::fmt::Write;

const MIN_WIDTH: usize = 4;
const MIN_HEIGHT: usize = 4;
const MAX_BITS: usize = 128;
const MAX_HEIGHT: usize = MAX_BITS / MIN_WIDTH - 1;

struct Shape {
    width: usize,
    height: usize,
    mask: &'static str,
}

struct ShapeIter {
    width: usize,
    height: usize,
}

impl Iterator for ShapeIter {
    type Item = Shape;

    fn next(&mut self) -> Option<Self::Item> {
        while self.height <= MAX_HEIGHT {
            if self.width > MAX_BITS / (self.height + 1) {
                self.height += 1;
                self.width = MIN_WIDTH;
                continue;
            }

            let shape = Shape {
                width: self.width,
                height: self.height,
                mask: mask_type(self.width, self.height),
            };
            self.width += 1;
            return Some(shape);
        }

        None
    }
}

fn supported_shapes() -> ShapeIter {
    ShapeIter {
        width: MIN_WIDTH,
        height: MIN_HEIGHT,
    }
}

fn mask_type(width: usize, height: usize) -> &'static str {
    mask_type_for_bits(width * (height + 1))
}

fn mask_type_for_bits(bits: usize) -> &'static str {
    match bits {
        0..=32 => "u32",
        33..=64 => "u64",
        _ => "u128",
    }
}

/// Implements `storage` and `marker` for every supported `Board<W, H>` shape.
///
/// Emits implementations for all boards with `W >= 4`, `H >= 4`, and
/// `W * (H + 1) <= 128`, choosing the smallest supported integer bitmask type
/// (`u32`, `u64`, or `u128`) that fits each board.
///
/// The arguments are unqualified identifiers already in scope: the board type,
/// the sealed storage trait, and the public shape marker trait, in that order.
///
/// ```compile_fail
/// struct Board<const W: usize, const H: usize>;
/// trait Storage { type BitMask; }
/// trait Marker {}
/// connect4_engine_macro::impl_board_shapes!(Board Storage Marker);
/// ```
#[proc_macro]
pub fn impl_board_shapes(input: TokenStream) -> TokenStream {
    let names = match parse_names(input) {
        Ok(names) => names,
        Err(message) => return compile_error(&message),
    };

    let [board, storage, marker] = names;

    let mut output = String::new();
    for shape in supported_shapes() {
        writeln!(
            output,
            "impl {storage} for {board}<{}, {}> {{
                type BitMask = {};
            }}
            impl {marker} for {board}<{}, {}> {{}}",
            shape.width, shape.height, shape.mask, shape.width, shape.height
        )
        .unwrap();
    }

    output.parse().unwrap()
}

fn parse_names(input: TokenStream) -> Result<[String; 3], String> {
    let mut tokens = input.into_iter();
    let board = expect_ident(&mut tokens, "board type")?;
    expect_comma(&mut tokens)?;
    let storage = expect_ident(&mut tokens, "storage trait")?;
    expect_comma(&mut tokens)?;
    let marker = expect_ident(&mut tokens, "shape marker trait")?;

    if let Some(token) = tokens.next() {
        return Err(format!("unexpected token `{token}` after arguments"));
    }

    Ok([board, storage, marker])
}

fn expect_ident(
    tokens: &mut impl Iterator<Item = TokenTree>,
    description: &str,
) -> Result<String, String> {
    match tokens.next() {
        Some(TokenTree::Ident(ident)) => Ok(ident.to_string()),
        Some(token) => Err(format!("expected {description}, found `{token}`")),
        None => Err(format!("missing {description}")),
    }
}

fn expect_comma(tokens: &mut impl Iterator<Item = TokenTree>) -> Result<(), String> {
    match tokens.next() {
        Some(TokenTree::Punct(punct)) if punct.as_char() == ',' => Ok(()),
        Some(token) => Err(format!("expected `,`, found `{token}`")),
        None => Err("expected `,`".to_string()),
    }
}

fn compile_error(message: &str) -> TokenStream {
    let literal = format!("{message:?}");
    format!("compile_error!({literal});").parse().unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_shape_count_and_bounds_are_exact() {
        let shapes: Vec<_> = supported_shapes().collect();

        assert_eq!(shapes.len(), 157);
        assert_eq!(
            (shapes[0].width, shapes[0].height, shapes[0].mask),
            (4, 4, "u32")
        );
        assert_eq!(
            (
                shapes.last().unwrap().width,
                shapes.last().unwrap().height,
                shapes.last().unwrap().mask
            ),
            (4, 31, "u128")
        );

        for shape in shapes {
            assert!(shape.width >= MIN_WIDTH);
            assert!(shape.height >= MIN_HEIGHT);
            assert!(shape.width * (shape.height + 1) <= MAX_BITS);
        }
    }

    #[test]
    fn shape_bitmask_boundaries_are_exact() {
        let masks: Vec<_> = supported_shapes()
            .map(|shape| (shape.width, shape.height, shape.mask))
            .filter(|&(w, h, _)| {
                (w, h) == (4, 4)
                    || (w, h) == (6, 4)
                    || (w, h) == (7, 4)
                    || (w, h) == (8, 7)
                    || (w, h) == (9, 7)
            })
            .collect();

        assert_eq!(
            masks,
            vec![
                (4, 4, "u32"),
                (6, 4, "u32"),
                (7, 4, "u64"),
                (8, 7, "u64"),
                (9, 7, "u128")
            ]
        );
    }

    #[test]
    fn mask_type_uses_smallest_supported_primitive() {
        assert_eq!(mask_type_for_bits(8), "u32");
        assert_eq!(mask_type_for_bits(25), "u32");
        assert_eq!(mask_type_for_bits(32), "u32");
        assert_eq!(mask_type_for_bits(33), "u64");
        assert_eq!(mask_type_for_bits(64), "u64");
        assert_eq!(mask_type_for_bits(65), "u128");
        assert_eq!(mask_type_for_bits(128), "u128");
    }
}
