//! Japanese text layout.
//!
//! The library sets Japanese text, with ruby and emphasis marks, in vertical
//! or horizontal lines.

#![forbid(unsafe_code)]
#![deny(
    clippy::expect_used,
    clippy::panic,
    clippy::todo,
    clippy::unimplemented,
    clippy::unreachable,
    clippy::unwrap_used
)]
#![cfg_attr(test, allow(clippy::expect_used, clippy::panic, clippy::unwrap_used))]

mod document;
mod font;
mod geometry;
mod position;

pub use document::{Block, Decoration, Document, Emphasis, Image, Paragraph, Run};
pub use font::{Axis, Font, FontData, FontError, Variation};
pub use geometry::{Point, Rect, Size};
pub use position::{PositionRange, TextPosition};

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn public_types_cross_threads() {
        assert_send_sync::<(Document, Font, FontData, FontError)>();
    }
}
