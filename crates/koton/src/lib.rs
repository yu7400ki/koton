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
mod drawing;
mod font;
mod geometry;
mod layout;
mod options;
mod position;
mod typeset;

pub use document::{Block, Decoration, Document, Emphasis, Image, Paragraph, Run};
pub use drawing::{
    Glyph, GlyphRun, Item, Orientation, Painter, PlacedImage, Role, Shape, ShapeKind,
};
pub use font::{Axis, Font, FontData, FontError, Substitution, Variation};
pub use geometry::{Point, Rect, Size};
pub use layout::{Hit, Layout, LayoutError, Line, LineRect, MissingCharacter, Page};
pub use options::{Frame, LayoutOptions, Metrics, WritingMode};
pub use position::{PositionRange, TextPosition};

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn public_types_cross_threads() {
        assert_send_sync::<(Document, Font, FontData, FontError)>();
        assert_send_sync::<(LayoutOptions, Frame, Layout, LayoutError)>();
        assert_send_sync::<(Page<'_>, Line<'_>, GlyphRun<'_>, Glyph<'_>, Item<'_>)>();
    }
}
